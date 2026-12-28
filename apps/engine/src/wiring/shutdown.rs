//! Serving until we are told to stop, and stopping without cutting answers off.

use std::future::pending;
use std::time::Duration;

use axum::Router;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

// on a deploy we get told to stop. we take no new requests but let the running answers finish,
// for a limited time. without the limit one stuck request could block the deploy forever.
/// Serves until the shutdown signal, then gives in-flight requests grace to finish.
pub(super) async fn serve_until_shutdown(
    listener: TcpListener,
    router: Router,
    grace: Duration,
) -> anyhow::Result<()> {
    let (stopping, told_to_stop) = oneshot::channel();
    let server = axum::serve(listener, router).with_graceful_shutdown(async move {
        shutdown_signal().await;
        // The receiver is gone only when the server has already stopped.
        let _ = stopping.send(());
    });
    // The grace period bounds how long in-flight requests may finish.
    tokio::select! {
        result = server => result?,
        () = grace_over(told_to_stop, grace) => {
            tracing::warn!(grace_secs = grace.as_secs(), "grace expired; dropping in-flight requests");
        }
    }
    Ok(())
}

/// Resolves grace after the shutdown signal, and never if it does not arrive.
async fn grace_over(told_to_stop: oneshot::Receiver<()>, grace: Duration) {
    if told_to_stop.await.is_err() {
        pending::<()>().await;
    }
    tokio::time::sleep(grace).await;
}

/// Resolves on Ctrl-C or SIGTERM.
async fn shutdown_signal() {
    tokio::select! {
        () = ctrl_c() => {}
        () = terminate() => {}
    }
    tracing::info!("shutting down");
}

/// Resolves on Ctrl-C, and never when it cannot be listened for.
async fn ctrl_c() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "could not listen for ctrl-c");
        pending::<()>().await;
    }
}

/// Resolves on SIGTERM, and never when it cannot be listened for.
#[cfg(unix)]
async fn terminate() {
    use tokio::signal::unix::{SignalKind, signal};

    match signal(SignalKind::terminate()) {
        Ok(mut sigterm) => {
            sigterm.recv().await;
        }
        Err(error) => {
            tracing::error!(%error, "could not listen for SIGTERM");
            pending::<()>().await;
        }
    }
}

/// There is no SIGTERM here, so this never resolves.
#[cfg(not(unix))]
async fn terminate() {
    pending::<()>().await;
}
