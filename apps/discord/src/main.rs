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
    if let Err(error) = dotenvy::dotenv()
        && !error.not_found()
    {
        return Err(anyhow::anyhow!(".env: {error}"));
    }
    let config = core::config::Config::load()?;
    let _guard = core::telemetry::init(&config.telemetry, &config.app.env, &config.app.log_level)?;
    tracing::info!(env = %config.app.env, engine = %config.engine.base_url, "discord starting");
    bot::run(config).await
}
