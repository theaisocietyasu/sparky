//! SparkyAI Discord bot: slash commands, engine HTTP calls, cited replies. Never links the engine.

// the bot is deliberately dumb. it doesnt know what a model or a tool is, it only turns discord
// messages into http calls to the engine and draws whatever comes back. so the web page can use
// the same engine, and we can restart one without the other.

mod access;
mod analytics;
mod bot;
mod core;
mod engine;
mod render;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if let Err(e) = dotenvy::dotenv()
        && !e.not_found()
    {
        return Err(anyhow::anyhow!(".env: {e}"));
    }
    let cfg = core::config::Config::load()?;
    let _guard = core::telemetry::init(&cfg.telemetry, &cfg.app.env, &cfg.app.log_level)?;
    tracing::info!(env = %cfg.app.env, engine = %cfg.engine.base_url, "discord starting");
    bot::run(cfg).await
}
