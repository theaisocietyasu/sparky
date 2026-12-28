//! Logging and OpenTelemetry export over OTLP/HTTP protobuf to Phoenix.

// two outputs from the same events: log lines for reading right now, and spans to phoenix, where
// one question is shown as a tree (this turn -> this model call -> these tools) with the time for
// each. when something is slow, the tree shows you where.

use std::collections::HashMap;
use std::time::Duration;

use opentelemetry::{KeyValue, trace::TracerProvider as _};
use opentelemetry_otlp::{Protocol, SpanExporter, WithExportConfig, WithHttpConfig};
use opentelemetry_sdk::{Resource, trace::Sampler, trace::SdkTracerProvider};
use secrecy::ExposeSecret;
use tracing::Subscriber;
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt, util::SubscriberInitExt};

use crate::core::config::{Telemetry, non_empty};

/// The OTLP/HTTP traces path, fixed by the protocol. Phoenix serves it under phoenix_url.
const OTLP_TRACES_PATH: &str = "/v1/traces";

/// Resource attribute naming the Phoenix project a span belongs to.
const PROJECT_NAME: &str = "openinference.project.name";

/// Keeps the OTLP exporter alive; flushes on drop. Drop it outside a tokio runtime.
pub struct Guard {
    otel: Option<SdkTracerProvider>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(provider) = self.otel.take()
            && let Err(error) = provider.shutdown()
        {
            tracing::warn!(%error, "trace export shutdown failed");
        }
    }
}

/// The Phoenix traces endpoint, or None when phoenix_url is unset or empty.
pub fn phoenix_url(config: &Telemetry) -> Option<String> {
    config
        .phoenix_url
        .as_deref()
        .map(|url| url.trim().trim_end_matches('/'))
        .filter(|url| !url.is_empty())
        .map(|url| format!("{url}{OTLP_TRACES_PATH}"))
}

/// The bearer header, empty when phoenix_api_key is empty.
fn headers(config: &Telemetry) -> HashMap<String, String> {
    let key = config.phoenix_api_key.expose_secret().trim();
    if key.is_empty() {
        return HashMap::new();
    }
    HashMap::from([("Authorization".to_owned(), format!("Bearer {key}"))])
}

/// One OTLP/HTTP protobuf exporter to url.
fn exporter(config: &Telemetry, url: String) -> anyhow::Result<SpanExporter> {
    Ok(SpanExporter::builder()
        .with_http()
        .with_protocol(Protocol::HttpBinary)
        .with_endpoint(url)
        .with_headers(headers(config))
        .with_timeout(Duration::from_secs(config.export_timeout_secs))
        .build()?)
}

/// The resource every exported span carries: service, environment, and Phoenix project.
pub fn resource(config: &Telemetry, service: &str, env: &str) -> Resource {
    Resource::builder()
        .with_service_name(service.to_owned())
        .with_attribute(KeyValue::new("deployment.environment", env.to_owned()))
        .with_attribute(KeyValue::new(PROJECT_NAME, config.project_name.clone()))
        .build()
}

/// The tracer provider exporting every span to Phoenix, or None when it is not configured.
pub fn provider(
    config: &Telemetry,
    service: &str,
    env: &str,
) -> anyhow::Result<Option<SdkTracerProvider>> {
    let Some(url) = phoenix_url(config) else {
        return Ok(None);
    };
    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(exporter(config, url)?)
        .with_sampler(Sampler::ParentBased(Box::new(Sampler::TraceIdRatioBased(
            config.sample_ratio,
        ))))
        .with_resource(resource(config, service, env))
        .build();
    Ok(Some(provider))
}

/// Installs the global tracing subscriber with fmt and an optional OTLP layer; call outside tokio.
pub fn init(
    config: &Telemetry,
    service: &str,
    env: &str,
    log_level: &str,
) -> anyhow::Result<Guard> {
    let service = non_empty(config.service_name.as_deref()).unwrap_or(service);
    let otel = provider(config, service, env)?;
    if let Some(provider) = &otel {
        opentelemetry::global::set_tracer_provider(provider.clone());
    }
    // the http libraries make spans too, hundreds of them per question, and ours would drown in
    // there. so only the spans of this crate are exported.
    let prefix = own_prefix(config);
    let otel_layer = otel.as_ref().map(|provider| {
        tracing_opentelemetry::layer()
            .with_tracer(provider.tracer(service.to_owned()))
            .with_filter(filter_fn(move |meta| meta.target().starts_with(&prefix)))
    });
    tracing_subscriber::registry()
        .with(log_filter(log_level)?)
        .with(log_layer(env))
        .with(otel_layer)
        .init();
    if otel.is_none() {
        tracing::warn!("telemetry.phoenix_url is unset; trace export is off");
    }
    Ok(Guard { otel })
}

/// Which log lines are written: RUST_LOG when it is set, else the level of the config.
fn log_filter(log_level: &str) -> anyhow::Result<EnvFilter> {
    match std::env::var("RUST_LOG") {
        Ok(spec) => {
            EnvFilter::try_new(&spec).map_err(|error| anyhow::anyhow!("RUST_LOG {spec:?}: {error}"))
        }
        Err(_) => EnvFilter::try_new(log_level)
            .map_err(|error| anyhow::anyhow!("app.log_level {log_level:?}: {error}")),
    }
}

/// How log lines look: made for eyes in development, one JSON object per line elsewhere.
fn log_layer<S>(env: &str) -> Box<dyn Layer<S> + Send + Sync>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
{
    if env == "development" {
        tracing_subscriber::fmt::layer().pretty().boxed()
    } else {
        tracing_subscriber::fmt::layer().json().boxed()
    }
}

/// What the target of our own spans starts with.
fn own_prefix(config: &Telemetry) -> String {
    non_empty(config.span_target_prefix.as_deref())
        .unwrap_or("engine")
        .to_owned()
}
