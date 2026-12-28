//! SparkyAI engine: agent, HTTP surface, and store adapters behind the harness traits.

mod core;
mod routes;
mod runtime;
mod stores;
mod wiring;

/// Starts telemetry outside the tokio runtime, serves, then drops the runtime first.
fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // this binary is two programs. "engine sandbox-run ..." is the locked down child that runs
    // the students command, and without arguments its the normal server.
    if let [name, rest @ ..] = args.as_slice()
        && name == runtime::tools::sandbox::wasm::runner::SUBCOMMAND
    {
        std::process::exit(runtime::tools::sandbox::wasm::runner::main(rest));
    }
    if !args.is_empty() {
        anyhow::bail!("usage: engine");
    }
    if let Err(error) = dotenvy::dotenv()
        && !error.not_found()
    {
        return Err(anyhow::anyhow!(".env: {error}"));
    }
    let config = core::config::Config::load()?;
    let guard = core::telemetry::init(
        &config.telemetry,
        "engine",
        &config.app.env,
        &config.app.log_level,
    )?;
    tracing::info!(env = %config.app.env, "engine starting");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let done = runtime.block_on(wiring::serve(config));
    // the order matters here. stop all the work first, then drop the guard, because the guard
    // sends out the last traces.
    drop(runtime);
    drop(guard);
    done
}
