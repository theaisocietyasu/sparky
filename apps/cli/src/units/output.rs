//! Reading what child processes print: plain text lines and docker compose ps rows.

use std::collections::HashMap;
use std::iter::Peekable;
use std::str::Chars;

use crate::core::types::{ComposePsRow, ServiceState};

/// The character every ANSI escape sequence starts with.
const ESCAPE: char = '\x1b';

// programs print colors as invisible codes, like esc[31m for red. in our own ui they would mess
// up the screen, so we take them out.
/// Removes ANSI escape sequences and every control character except tab.
pub fn sanitize_line(line: &str) -> String {
    let mut clean = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(character) = chars.next() {
        if character == ESCAPE {
            skip_escape_sequence(&mut chars);
        } else if character == '\t' || !character.is_control() {
            clean.push(character);
        }
    }
    clean
}

/// Reads past the rest of an escape sequence: a bracket, then everything up to a letter.
fn skip_escape_sequence(chars: &mut Peekable<Chars<'_>>) {
    if chars.next_if_eq(&'[').is_none() {
        return;
    }
    for character in chars.by_ref() {
        if character.is_ascii_alphabetic() {
            break;
        }
    }
}

// depending on the version, docker compose prints one json list or one json object per line. we
// take both.
/// Parses docker compose ps json output, as an array or one object per line.
pub fn parse_ps(raw: &str) -> Result<HashMap<String, ServiceState>, String> {
    let mut states = HashMap::new();
    for row in read_ps_rows(raw)? {
        let state = ServiceState {
            state: row.state,
            health: row.health,
            exit_code: row.exit_code,
        };
        states.insert(row.service, state);
    }
    Ok(states)
}

fn read_ps_rows(raw: &str) -> Result<Vec<ComposePsRow>, String> {
    if let Ok(rows) = serde_json::from_str(raw) {
        return Ok(rows);
    }
    let mut rows = Vec::new();
    for line in raw.lines().filter(|line| !line.trim().is_empty()) {
        let row = serde_json::from_str(line).map_err(|error| format!("compose ps row: {error}"))?;
        rows.push(row);
    }
    Ok(rows)
}
