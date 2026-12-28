//! Starts, stops, streams unit output. Hosts run via setsid; compose runs via docker compose.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::mpsc::UnboundedSender;

use crate::core::types::{Event, Kind, LogLine, RunnerError, ServiceState, Stream, Unit};
use crate::units::output::{parse_ps, sanitize_line};

const COMPOSE_FILE: &str = "deploy/compose.yml";
/// Every profile the compose file has.
const PROFILES: [&str; 6] = ["phoenix", "model", "crawl", "db", "metrics", "gpu-metrics"];

/// Owns the children the console started.
pub struct Runner {
    root: PathBuf,
    event_sender: UnboundedSender<Event>,
    /// Process-group ids of host processes and tasks, by unit id.
    groups: HashMap<String, u32>,
    /// The docker compose logs -f children, by service name.
    followers: HashMap<String, Child>,
    /// Longest line kept from a unit's output.
    line_chars: usize,
    /// Variables this process took from .env rather than from the shell.
    from_dotenv: HashSet<String>,
}

impl Runner {
    /// A runner working from the repo root.
    pub fn new(root: PathBuf, event_sender: UnboundedSender<Event>, line_chars: usize) -> Self {
        let from_dotenv = read_dotenv(&root)
            .into_iter()
            .filter(|(key, value)| std::env::var(key).is_ok_and(|current| current == *value))
            .map(|(key, _)| key)
            .collect();
        Self {
            root,
            event_sender,
            groups: HashMap::new(),
            followers: HashMap::new(),
            line_chars,
            from_dotenv,
        }
    }

    /// Starts a unit. Services come up detached and are then followed.
    pub fn start(&mut self, unit: &Unit) -> Result<(), RunnerError> {
        match &unit.kind {
            Kind::Service { service, profile } => {
                let mut command = compose(&self.root, profile.as_deref());
                command.args(["up", "-d", service]);
                self.spawn_streaming(&unit.id, command, true)?;
                self.follow(service)
            }
            Kind::Process | Kind::Task => {
                // just starts cargo, cargo starts the engine. if we only kill just, the engine
                // keeps running with nobody watching it. setsid puts all of them in one group,
                // and then we can stop the whole group at once (thats the minus in front of the
                // number in kill).
                let mut command = Command::new("setsid");
                command.arg("just").args(&unit.args);
                self.spawn_streaming(&unit.id, command, true)
            }
            // The engine starts and stops its own containers; the console asks it to.
            Kind::Sandbox(_) => Ok(()),
        }
    }

    /// Stops a unit. Host trees get SIGTERM, services get compose stop.
    pub fn stop(&mut self, unit: &Unit) -> Result<(), RunnerError> {
        match &unit.kind {
            Kind::Service { service, profile } => {
                self.unfollow(service);
                let mut command = compose(&self.root, profile.as_deref());
                command.args(["stop", service]);
                self.spawn_streaming(&unit.id, command, false)
            }
            Kind::Process | Kind::Task => {
                if let Some(pgid) = self.groups.remove(&unit.id) {
                    self.note(&unit.id, format!("stopping process group {pgid}"));
                    let mut kill = Command::from(kill_group(pgid));
                    kill.spawn().map_err(|source| RunnerError::Spawn {
                        command: format!("kill -TERM -- -{pgid}"),
                        source,
                    })?;
                }
                Ok(())
            }
            Kind::Sandbox(_) => Ok(()),
        }
    }

    /// Whether a host process or task started here is still tracked.
    pub fn owns(&self, unit_id: &str) -> bool {
        self.groups.contains_key(unit_id)
    }

    /// Drops the record of a process group after its child exited.
    pub fn forget(&mut self, unit_id: &str) {
        self.groups.remove(unit_id);
    }

    /// Begins streaming the container logs of a service, if not already.
    pub fn follow(&mut self, service: &str) -> Result<(), RunnerError> {
        if self.followers.contains_key(service) {
            return Ok(());
        }
        let mut command = compose_all_profiles(&self.root);
        command.args(["logs", "-f", "--tail", "200", "--no-color", service]);
        let child = self.spawn_piped(service, command, false)?;
        self.followers.insert(service.to_owned(), child);
        Ok(())
    }

    /// Stops following the logs of a service.
    pub fn unfollow(&mut self, service: &str) {
        if let Some(mut child) = self.followers.remove(service)
            && let Err(error) = child.start_kill()
        {
            self.note(service, format!("stop following logs: {error}"));
        }
    }

    /// Kills every host process and follower. Compose services are left running.
    pub fn shutdown(&mut self) {
        let services: Vec<String> = self.followers.keys().cloned().collect();
        for service in services {
            self.unfollow(&service);
        }
        for pgid in self.groups.values() {
            // The terminal is being restored; a failed kill has no pane to report to.
            let _ = kill_group(*pgid).status();
        }
        self.groups.clear();
    }

    /// One docker compose ps -a --format json snapshot, keyed by service.
    pub async fn service_states(root: &Path) -> Result<HashMap<String, ServiceState>, String> {
        let output = compose_all_profiles(root)
            .args(["ps", "-a", "--format", "json"])
            .output()
            .await
            .map_err(|error| format!("docker compose ps: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "docker compose ps: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        parse_ps(&String::from_utf8_lossy(&output.stdout))
    }

    /// Spawns a process, streams stdout and stderr as log lines, and reports the exit.
    fn spawn_streaming(
        &mut self,
        unit_id: &str,
        command: Command,
        track: bool,
    ) -> Result<(), RunnerError> {
        let mut child = self.spawn_piped(unit_id, command, true)?;
        if track && let Some(pid) = child.id() {
            self.groups.insert(unit_id.to_owned(), pid);
        }
        let event_sender = self.event_sender.clone();
        let id = unit_id.to_owned();
        tokio::spawn(async move {
            let code = match child.wait().await {
                Ok(status) => status.code(),
                Err(error) => {
                    send_note(&event_sender, &id, format!("wait failed: {error}"));
                    None
                }
            };
            // A send error means the UI has exited.
            let _ = event_sender.send(Event::Exited { unit: id, code });
        });
        Ok(())
    }

    fn spawn_piped(
        &self,
        unit_id: &str,
        mut command: Command,
        announce: bool,
    ) -> Result<Child, RunnerError> {
        let line = command_line(command.as_std());
        self.apply_dotenv(&mut command);
        command
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(false)
            .env("CARGO_TERM_COLOR", "never")
            .env("NO_COLOR", "1");
        let mut child = command.spawn().map_err(|source| RunnerError::Spawn {
            command: line.clone(),
            source,
        })?;
        if announce {
            self.note(unit_id, format!("$ {line}"));
        }
        if let Some(stdout) = child.stdout.take() {
            self.stream_lines(unit_id, Stream::Out, stdout);
        }
        if let Some(stderr) = child.stderr.take() {
            self.stream_lines(unit_id, Stream::Err, stderr);
        }
        Ok(child)
    }

    // so you can edit .env and restart one unit, without closing the console.
    /// Gives a child .env as it is now. A variable the shell set still wins.
    fn apply_dotenv(&self, command: &mut Command) {
        for key in &self.from_dotenv {
            command.env_remove(key);
        }
        for (key, value) in read_dotenv(&self.root) {
            if self.from_dotenv.contains(&key) || std::env::var_os(&key).is_none() {
                command.env(key, value);
            }
        }
    }

    /// Sends every line a child prints on one stream as a log event, on a task of its own.
    fn stream_lines<R>(&self, unit_id: &str, stream: Stream, reader: R)
    where
        R: tokio::io::AsyncRead + Unpin + Send + 'static,
    {
        let event_sender = self.event_sender.clone();
        let unit = unit_id.to_owned();
        let line_chars = self.line_chars;
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            loop {
                let line = match lines.next_line().await {
                    Ok(Some(text)) => {
                        LogLine::now(stream, cut_line(sanitize_line(&text), line_chars))
                    }
                    Ok(None) => break,
                    Err(error) => {
                        send_note(&event_sender, &unit, format!("log capture ended: {error}"));
                        break;
                    }
                };
                let event = Event::Log {
                    unit: unit.clone(),
                    line,
                };
                if event_sender.send(event).is_err() {
                    break;
                }
            }
        });
    }

    fn note(&self, unit_id: &str, text: String) {
        send_note(&self.event_sender, unit_id, text);
    }
}

/// Writes a line of the console's own into a unit's log.
fn send_note(event_sender: &UnboundedSender<Event>, unit_id: &str, text: String) {
    // A send error means the UI has exited.
    let _ = event_sender.send(Event::Log {
        unit: unit_id.to_owned(),
        line: LogLine::now(Stream::Meta, text),
    });
}

/// Asks a whole process group to stop.
fn kill_group(pgid: u32) -> std::process::Command {
    let mut kill = std::process::Command::new("kill");
    kill.args(["-TERM", "--", &format!("-{pgid}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    kill
}

/// docker compose on our file, with one profile switched on when the service needs it.
fn compose(root: &Path, profile: Option<&str>) -> Command {
    let mut command = Command::new("docker");
    command
        .args(["compose", "-f", COMPOSE_FILE])
        .current_dir(root);
    if let Some(profile) = profile {
        command.args(["--profile", profile]);
    }
    command
}

/// docker compose with every profile on, so it sees every service.
fn compose_all_profiles(root: &Path) -> Command {
    let mut command = compose(root, None);
    for profile in PROFILES {
        command.args(["--profile", profile]);
    }
    command
}

/// The pairs .env holds at this moment, or none when it is missing or unreadable.
fn read_dotenv(root: &Path) -> Vec<(String, String)> {
    dotenvy::from_path_iter(root.join(".env"))
        .map_or_default(|pairs| pairs.filter_map(Result::ok).collect())
}

/// The command as you would type it, for the log.
fn command_line(command: &std::process::Command) -> String {
    let mut parts = vec![command.get_program().to_string_lossy().into_owned()];
    parts.extend(
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned()),
    );
    parts.join(" ")
}

/// Cuts a line longer than line_chars and says so. Zero keeps every line whole.
fn cut_line(text: String, line_chars: usize) -> String {
    if line_chars == 0 || text.chars().count() <= line_chars {
        return text;
    }
    text.chars().take(line_chars).collect::<String>() + " [line cut]"
}
