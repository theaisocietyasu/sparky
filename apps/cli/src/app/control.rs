//! Starting, stopping and restarting a unit, and the commands that ask for it.

use std::time::{Duration, Instant};

use super::{App, UnitState};
use crate::core::types::{Command, Event, Focus, Kind, SandboxUnit, Status, Unit};
use crate::units;
use crate::units::health;
use crate::units::sandbox;

impl App {
    pub(super) fn toggle_selected(&mut self) {
        if self.current().status.is_active() {
            self.stop_selected();
        } else {
            let id = self.current().unit.id.clone();
            self.start_by_id(&id);
        }
    }
    pub(super) fn stop_selected(&mut self) {
        let id = self.current().unit.id.clone();
        self.stop_by_id(&id);
    }
    pub(super) fn restart_selected(&mut self) {
        let id = self.current().unit.id.clone();
        self.restart_by_id(&id);
    }
    pub(super) fn start_by_id(&mut self, id: &str) {
        let Some(index) = self.index_of(id) else {
            self.notice = Some(format!("no unit {id:?}"));
            return;
        };
        if self.units[index].status.is_active() {
            self.notice = Some(format!("{id} is already running"));
            return;
        }
        let unit = self.units[index].unit.clone();
        self.selected = index;
        if let Kind::Sandbox(which) = &unit.kind {
            self.ask_engine(which, true);
            return;
        }
        if let Some(address) = self.taken_address(&unit) {
            self.notice = Some(format!(
                "{id} is already served on {address} by something this console did not start"
            ));
            return;
        }
        match self.runner.start(&unit) {
            Ok(()) => {
                let state = &mut self.units[index];
                state.status = match unit.kind {
                    Kind::Service { .. } => Status::Starting,
                    // A sandbox row returns above; the next report says what it is.
                    Kind::Sandbox(_) | Kind::Process | Kind::Task => Status::Running,
                };
                state.started_at = Some(Instant::now());
                state.follow = true;
                self.notice = Some(format!("started {id}"));
            }
            Err(error) => {
                self.units[index].status = Status::Failed(error.to_string());
                self.notice = Some(error.to_string());
            }
        }
    }
    /// Asks the engine to switch the sandbox or kill one container, off its own task.
    fn ask_engine(&mut self, which: &SandboxUnit, on: bool) {
        let endpoint = self.sandbox.clone();
        let event_sender = self.event_sender.clone();
        match which {
            SandboxUnit::Switch => {
                self.notice = Some(
                    if on {
                        "offering the sandbox"
                    } else {
                        "taking the sandbox away"
                    }
                    .to_owned(),
                );
                tokio::spawn(async move {
                    let _ =
                        event_sender.send(Event::SandboxActed(sandbox::switch(endpoint, on).await));
                });
            }
            SandboxUnit::Session { .. } if on => {
                self.notice =
                    Some("the agent starts a container itself when it next runs a command".into());
            }
            SandboxUnit::Session { container } => {
                let container = container.clone();
                self.notice = Some(format!("killing {container}"));
                tokio::spawn(async move {
                    let _ = event_sender.send(Event::SandboxActed(
                        sandbox::kill(endpoint, container).await,
                    ));
                });
            }
        }
    }

    // you started the engine in another terminal an hour ago and forgot. without this check the
    // second one dies with "address in use" somewhere in the logs.
    /// Address a process unit would bind, if free. None for compose services.
    fn taken_address(&self, unit: &Unit) -> Option<String> {
        if !matches!(unit.kind, Kind::Process) || self.runner.owns(&unit.id) {
            return None;
        }
        let address = health::address_of(unit.url.as_deref()?)?;
        let timeout = Duration::from_millis(self.config.cli.port_check_ms.max(1));
        health::is_served(&address, timeout).then_some(address)
    }

    pub(super) fn stop_by_id(&mut self, id: &str) {
        let Some(index) = self.index_of(id) else {
            self.notice = Some(format!("no unit {id:?}"));
            return;
        };
        let unit = self.units[index].unit.clone();
        if let Kind::Sandbox(which) = &unit.kind {
            self.selected = index;
            self.ask_engine(which, false);
            return;
        }
        if !self.units[index].status.is_active() && !self.runner.owns(id) {
            self.notice = Some(format!("{id} is not running"));
            return;
        }
        match self.runner.stop(&unit) {
            Ok(()) => {
                self.units[index].stopping = true;
                self.notice = Some(format!("stopping {id}"));
            }
            Err(error) => self.notice = Some(error.to_string()),
        }
    }

    // restart cant be stop and then start right away, because stopping takes a moment. so we only
    // remember that you want it back, and start it when the exit event comes in.
    pub(super) fn restart_by_id(&mut self, id: &str) {
        let Some(index) = self.index_of(id) else {
            self.notice = Some(format!("no unit {id:?}"));
            return;
        };
        if self.units[index].status.is_active() || self.runner.owns(id) {
            self.units[index].restart_pending = true;
            self.stop_by_id(id);
        } else {
            self.start_by_id(id);
        }
    }

    /// Executes a parsed command.
    pub(super) fn run(&mut self, command: Command) {
        match command {
            Command::Quit => self.should_quit = true,
            Command::Start(id) => self.start_by_id(&id),
            Command::Stop(id) => self.stop_by_id(&id),
            Command::Restart(id) => self.restart_by_id(&id),
            Command::Just(args) => self.run_recipe(&args),
            Command::Help => self.help = true,
            Command::Clear => self.current_mut().logs.clear(),
            Command::Unknown(text) => {
                self.notice = Some(format!("unknown command {text:?}; try :help"));
            }
        }
    }
    pub(super) fn run_recipe(&mut self, args: &[String]) {
        if args.is_empty() {
            self.notice = Some("usage: :just <recipe> [args]".into());
            return;
        }
        let unit = units::task(args, "ad-hoc");
        self.selected = if let Some(index) = self.index_of(&unit.id) {
            index
        } else {
            self.units
                .push(UnitState::new(unit.clone(), self.config.cli.log_lines));
            self.units.len() - 1
        };
        self.focus = Focus::Logs;
        self.start_by_id(&unit.id);
    }
}

/// Parses the text typed after a colon.
pub fn parse_command(text: &str) -> Command {
    let mut words = text.split_whitespace();
    let Some(head) = words.next() else {
        return Command::Unknown(String::new());
    };
    let rest: Vec<String> = words.map(str::to_owned).collect();
    let arg = rest.join(" ");
    match head {
        "q" | "quit" => Command::Quit,
        "start" | "up" if !arg.is_empty() => Command::Start(arg),
        "stop" | "down" if !arg.is_empty() => Command::Stop(arg),
        "restart" if !arg.is_empty() => Command::Restart(arg),
        "just" => Command::Just(rest),
        "help" | "h" => Command::Help,
        "clear" => Command::Clear,
        // not one of our commands? then its probably a just recipe, so ":check" works without
        // typing ":just check".
        _ => Command::Just(std::iter::once(head.to_owned()).chain(rest).collect()),
    }
}
