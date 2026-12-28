//! Reading what child processes print: plain text lines and docker compose ps rows.

use std::collections::HashMap;

use crate::core::types::{ComposePsRow, ServiceState};

// programs print colors as invisible codes, like esc[31m for red. in our own ui they would mess
// up the screen, so we take them out.
/// Removes ANSI escape sequences and every control character except tab.
pub fn sanitize_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for escape in chars.by_ref() {
                    if escape.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        // Tabs are the only control character the pane keeps.
        if character.is_control() && character != '\t' {
            continue;
        }
        out.push(character);
    }
    out
}

// depending on the version, docker compose prints one json list or one json object per line. we
// take both.
/// Parses docker compose ps json output, as an array or one object per line.
pub fn parse_ps(raw: &str) -> Result<HashMap<String, ServiceState>, String> {
    let rows: Vec<ComposePsRow> = if raw.trim().is_empty() {
        Vec::new()
    } else if let Ok(rows) = serde_json::from_str::<Vec<ComposePsRow>>(raw) {
        rows
    } else {
        raw.lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                serde_json::from_str::<ComposePsRow>(line)
                    .map_err(|error| format!("compose ps row: {error}"))
            })
            .collect::<Result<_, _>>()?
    };
    Ok(rows
        .into_iter()
        .map(|row| {
            (
                row.service,
                ServiceState {
                    state: row.state,
                    health: row.health,
                    exit_code: row.exit_code,
                },
            )
        })
        .collect())
}
