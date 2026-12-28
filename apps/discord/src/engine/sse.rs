//! Server-sent event framing and decoding for the engine /chat/stream endpoint.

// sse is about the simplest protocol there is. an event is a few lines ("event: x", "data: y")
// and an empty line means its done.

use crate::core::types::{
    ChatResponse, ERROR_BODY_CHARS, EngineError, ErrorFrame, Progress, Update,
};

/// The update one named frame carries, or None for a frame the bot does not act on.
pub fn decode(name: &str, data: &str) -> Option<Update> {
    match name {
        "progress" => match serde_json::from_str::<Progress>(data) {
            Ok(progress) => Some(Update::Progress(progress)),
            Err(error) => {
                tracing::warn!(%error, "unreadable progress frame");
                None
            }
        },
        "answer" => Some(match serde_json::from_str::<ChatResponse>(data) {
            Ok(answer) => Update::Answer(Box::new(answer)),
            Err(error) => Update::Failed(EngineError::Transport(format!("bad body: {error}"))),
        }),
        "error" => {
            // The frame carries the status the JSON route would have used.
            let (status, body) = match serde_json::from_str::<ErrorFrame>(data) {
                Ok(frame) => (frame.status.unwrap_or(502), frame.error),
                Err(error) => {
                    tracing::warn!(%error, "unreadable error frame");
                    (502, data.chars().take(ERROR_BODY_CHARS).collect())
                }
            };
            Some(Update::Failed(EngineError::Status { status, body }))
        }
        _ => None,
    }
}

/// Takes the bytes of every complete frame out of pending as text, leaving a partial frame behind.
pub fn take_complete(pending: &mut Vec<u8>) -> String {
    let Some(end) = pending.windows(2).rposition(|pair| pair == b"\n\n") else {
        return String::new();
    };
    let complete: Vec<u8> = pending.drain(..end + 2).collect();
    String::from_utf8_lossy(&complete).into_owned()
}

/// Pulls every complete event and data frame out of buffer, leaving any partial tail behind.
pub fn drain_frames(buffer: &mut String) -> Vec<(String, String)> {
    let mut frames = Vec::new();
    while let Some(end) = buffer.find("\n\n") {
        let frame = buffer[..end].to_owned();
        buffer.drain(..end + 2);
        let (name, data) = parse_frame(&frame);
        if !data.is_empty() {
            frames.push((name, data));
        }
    }
    frames
}

/// The event name and the data of one frame. Several data lines are joined by a line break.
fn parse_frame(frame: &str) -> (String, String) {
    let mut name = String::new();
    let mut data = String::new();
    for line in frame.lines() {
        if let Some(rest) = line.strip_prefix("event:") {
            rest.trim().clone_into(&mut name);
        } else if let Some(rest) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(rest.trim_start());
        }
    }
    (name, data)
}
