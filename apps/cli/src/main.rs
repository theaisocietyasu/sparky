//! The sparky developer console: runs units, streams logs, and probes services in one TUI.

// one window for everything i need while developing: start and stop the engine, the bot, the
// containers, and read all the logs without 8 terminals.
//
// the design is one channel. keys, log lines, health checks, all of them only send events into
// it, and one loop reads them, changes the state and draws. nothing else touches the state, so
// there are no locks anywhere.

mod app;
mod core;
mod units;

use std::path::{Path, PathBuf};
use std::time::Duration;

use crossterm::event::{Event as TermEvent, EventStream, KeyEventKind};
use futures::StreamExt;
use tokio::sync::mpsc;

use crate::app::App;
use crate::core::types::Event;

/// How often the screen is redrawn when nothing else happens.
const TICK: Duration = Duration::from_millis(500);
/// How long to wait between two looks at docker compose.
const SERVICES_EVERY: Duration = Duration::from_secs(3);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let root = find_repo_root()?;
    load_dotenv(&root)?;
    let config = core::config::load()?;
    let targets = units::health::Targets::from_config(&config);

    let (event_sender, mut events) = mpsc::unbounded_channel::<Event>();
    let mut app = App::new(config, root.clone(), &event_sender)?;

    tokio::spawn(units::health::poll(targets, event_sender.clone()));
    tokio::spawn(units::sandbox::poll(
        app.sandbox.clone(),
        event_sender.clone(),
    ));
    tokio::spawn(poll_services(root, event_sender.clone()));
    tokio::spawn(send_ticks(event_sender.clone()));
    tokio::spawn(send_keys(event_sender));

    restore_terminal_on_panic();
    let mut terminal = ratatui::init();
    let outcome = run(&mut terminal, &mut app, &mut events).await;
    app.shutdown();
    ratatui::restore();
    outcome
}

fn find_repo_root() -> anyhow::Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    core::config::repo_root(&cwd).ok_or_else(|| {
        anyhow::anyhow!(
            "run from inside the SparkyAI repo (no justfile found above {})",
            cwd.display()
        )
    })
}

/// Reads .env into our own environment. A missing file is fine, a broken one is not.
fn load_dotenv(root: &Path) -> anyhow::Result<()> {
    match dotenvy::from_path(root.join(".env")) {
        Err(error) if !error.not_found() => Err(anyhow::anyhow!(".env: {error}")),
        _ => Ok(()),
    }
}

// a tui takes over the terminal. if we crash without giving it back, you're left with a broken
// shell where you cant see what you type.
fn restore_terminal_on_panic() {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        ratatui::restore();
        original_hook(info);
    }));
}

async fn run(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut App,
    events: &mut mpsc::UnboundedReceiver<Event>,
) -> anyhow::Result<()> {
    terminal.draw(|frame| app::ui::draw(frame, app))?;
    while let Some(event) = events.recv().await {
        app.handle(event);
        // a build prints hundreds of lines at once. one redraw for all of them and not one for
        // each.
        // Drains every queued event before the next redraw.
        while let Ok(more) = events.try_recv() {
            app.handle(more);
        }
        if app.should_quit {
            break;
        }
        terminal.draw(|frame| app::ui::draw(frame, app))?;
    }
    Ok(())
}

async fn send_ticks(event_sender: mpsc::UnboundedSender<Event>) {
    let mut interval = tokio::time::interval(TICK);
    loop {
        interval.tick().await;
        if event_sender.send(Event::Tick).is_err() {
            return;
        }
    }
}

async fn send_keys(event_sender: mpsc::UnboundedSender<Event>) {
    let mut stream = EventStream::new();
    while let Some(event) = stream.next().await {
        let mapped = match event {
            Ok(TermEvent::Key(key)) if key.kind == KeyEventKind::Press => Event::Key(key),
            Ok(TermEvent::Resize(_, _)) => Event::Resize,
            Ok(_) => continue,
            // Losing the keyboard shuts the console down.
            Err(error) => Event::InputLost(error.to_string()),
        };
        if event_sender.send(mapped).is_err() {
            return;
        }
    }
}

async fn poll_services(root: PathBuf, event_sender: mpsc::UnboundedSender<Event>) {
    loop {
        let states = units::runner::Runner::service_states(&root).await;
        if event_sender.send(Event::Services(states)).is_err() {
            return;
        }
        tokio::time::sleep(SERVICES_EVERY).await;
    }
}
