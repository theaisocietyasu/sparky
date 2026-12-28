//! Tool registration: search takes the schema Platform publishes.

use std::sync::Arc;

use figment::Figment;
use figment::providers::{Format, Toml};
use serde_json::Value;

use crate::core::config::Config;
use crate::core::tests::support::{FakeQueries, MemorySink, Recalling};
use crate::core::types::knowledge::query::QuerySourceInfo;
use crate::core::types::tools::ToolDefinition;
use crate::wiring::tools::{Personal, build_tools};

/// The sections with no defaults.
const BASE: &str = r#"
[app]
env = "test"
http_addr = "127.0.0.1:0"
log_level = "info"
[engine]
service_token = "t"
[discord]
guild_id = 1
[model]
base_url = "http://localhost:8000/v1"
api_key = ""
name = "m"
max_tokens = 256
[platform]
url = "https://platform.example.org"
token = "plat_x"
"#;

fn config() -> Config {
    match Figment::new().merge(Toml::string(BASE)).extract() {
        Ok(config) => config,
        Err(error) => unreachable!("the test config parses: {error}"),
    }
}

/// A registry that publishes these keys.
fn registry(keys: &[&str]) -> Vec<QuerySourceInfo> {
    keys.iter()
        .map(|key| QuerySourceInfo {
            key: (*key).to_owned(),
            description: String::new(),
            params: Vec::new(),
        })
        .collect()
}

/// Every tool definition the engine registers for config over a registry of keys.
async fn registered(config: &Config, keys: &[&str]) -> Vec<ToolDefinition> {
    registered_with(config, keys, Personal::default()).await
}

/// Every tool definition the engine registers for config over a registry of keys and personal stores.
async fn registered_with(
    config: &Config,
    keys: &[&str],
    personal: Personal,
) -> Vec<ToolDefinition> {
    let built = build_tools(
        config,
        Arc::new(FakeQueries::new(registry(keys))),
        None,
        personal,
    )
    .await;
    match built {
        Ok(registry) => registry.tools.definitions(),
        Err(error) => unreachable!("the tools build: {error}"),
    }
}

/// The source keys search offers.
fn live_sources(definitions: &[ToolDefinition]) -> Vec<String> {
    definitions
        .iter()
        .find(|d| d.name == "search")
        .and_then(|d| d.parameters.pointer("/properties/source/enum").cloned())
        .and_then(|keys| match keys {
            Value::Array(keys) => Some(
                keys.iter()
                    .filter_map(|k| k.as_str().map(str::to_owned))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn search_offers_the_sources_platform_publishes_and_no_old_search_tools() {
    let definitions = registered(&config(), &["events", "dining"]).await;
    assert_eq!(live_sources(&definitions), vec!["events", "dining"]);
    let old = definitions
        .iter()
        .filter(|d| d.name == "search_live" || d.name == "search_knowledge")
        .count();
    assert_eq!(old, 0);
}

#[tokio::test]
async fn upcoming_is_registered_only_with_a_source_and_follows_its_switch() {
    let names =
        |defs: Vec<ToolDefinition>| -> Vec<String> { defs.into_iter().map(|d| d.name).collect() };
    let none = names(registered(&config(), &["events"]).await);
    assert!(!none.iter().any(|n| n == "upcoming"), "{none:?}");
    let with = |extra: &str| -> Config {
        match Figment::new()
            .merge(Toml::string(&format!("{BASE}{extra}")))
            .extract()
        {
            Ok(config) => config,
            Err(error) => unreachable!("the test config parses: {error}"),
        }
    };
    let tasks = || Personal {
        memory: Some((
            Arc::new(Recalling::default()),
            Arc::new(MemorySink::default()),
        )),
        ..Personal::default()
    };
    let on = names(registered_with(&with(""), &["events"], tasks()).await);
    assert!(on.iter().any(|n| n == "upcoming"), "{on:?}");
    let off =
        names(registered_with(&with("[upcoming]\nenabled = false\n"), &["events"], tasks()).await);
    assert!(!off.iter().any(|n| n == "upcoming"), "{off:?}");
    let source_off = names(
        registered_with(
            &with("[tools]\ndisabled = [\"remember\"]\n"),
            &["events"],
            tasks(),
        )
        .await,
    );
    assert!(
        !source_off.iter().any(|n| n == "upcoming"),
        "{source_off:?}"
    );
}
