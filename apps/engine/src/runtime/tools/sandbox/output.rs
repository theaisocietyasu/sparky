//! Bounded command output: the head and tail of each stream, and of the text handed back.

use std::collections::VecDeque;
use std::process::ExitStatus;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use crate::core::types::tools::sandbox::SandboxOutput;

/// Longest a character gets in UTF-8.
const MAX_CHAR_BYTES: usize = 4;

/// Fewest bytes of a stream kept, whatever the character limit says.
const MIN_CAP_BYTES: usize = 1_024;

/// Bytes read from a stream at once.
const READ_BYTES: usize = 8_192;

/// Bytes of a stream to keep so that max_chars characters are surely among them.
pub(super) fn byte_cap(max_chars: usize) -> usize {
    max_chars.saturating_mul(MAX_CHAR_BYTES).max(MIN_CAP_BYTES)
}

// keep the start and the end, cut the middle. why? the start says what ran, and the error is
// always in the last lines.
/// Keeps the head and the tail of text, marking what was dropped between them.
pub(crate) fn clip(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if max == 0 || count <= max {
        return text.to_owned();
    }
    let head_len = max.div_ceil(2);
    let tail_len = max - head_len;
    let dropped = count - max;
    let head: String = text.chars().take(head_len).collect();
    let tail: String = text.chars().skip(count - tail_len).collect();
    format!("{head}\n[{dropped} characters cut]\n{tail}")
}

/// What a command produced, each stream held to its head and tail of cap bytes.
pub(super) struct Bounded {
    status: ExitStatus,
    stdout: Vec<u8>,
    pub(super) stderr: Vec<u8>,
}

impl Bounded {
    /// The exit code. A process ended by a signal has none and reports -1.
    pub(super) fn exit_code(&self) -> i32 {
        self.status.code().unwrap_or(-1)
    }

    /// What the caller gets back, each stream cut to max_chars.
    pub(super) fn into_output(self, max_chars: usize, session: Option<String>) -> SandboxOutput {
        SandboxOutput {
            exit_code: self.exit_code(),
            stdout: clip(&String::from_utf8_lossy(&self.stdout), max_chars),
            stderr: clip(&String::from_utf8_lossy(&self.stderr), max_chars),
            session,
        }
    }
}

/// Runs command and reads both streams, keeping at most cap bytes of each stream's head and tail.
pub(super) async fn bounded_output(command: Command, cap: usize) -> std::io::Result<Bounded> {
    bounded_input(command, cap, None).await
}

/// The same as bounded_output, with input written to standard input and then closed.
pub(super) async fn bounded_input(
    mut command: Command,
    cap: usize,
    input: Option<Vec<u8>>,
) -> std::io::Result<Bounded> {
    let mut child = command.spawn()?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        // A child that exits without reading its input is not a failure to start.
        let _ = stdin.write_all(&input).await;
        let _ = stdin.shutdown().await;
    }
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    // all three at once on purpose. a pipe holds only ~64 KB, so if nobody reads stderr while we
    // wait on stdout, the process blocks and we both wait forever.
    let (stdout, stderr, status) = tokio::join!(
        read_bounded(stdout, cap),
        read_bounded(stderr, cap),
        child.wait()
    );
    Ok(Bounded {
        status: status?,
        stdout,
        stderr,
    })
}

// `yes` prints forever. if we collected everything first and cut later, we'd be out of memory
// before we get to cut. so we only ever hold cap bytes of start and cap bytes of end, and count
// the rest.
/// The head and tail of a stream, cap bytes each, joined by a line naming what was dropped.
async fn read_bounded<R: AsyncRead + Unpin>(stream: Option<R>, cap: usize) -> Vec<u8> {
    let Some(mut stream) = stream else {
        return Vec::new();
    };
    let mut head: Vec<u8> = Vec::new();
    let mut tail: VecDeque<u8> = VecDeque::new();
    let mut dropped: usize = 0;
    let mut buffer = vec![0u8; READ_BYTES];
    loop {
        let count = match stream.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(count) => count,
        };
        let chunk = buffer.get(..count).unwrap_or_default();
        let room = cap.saturating_sub(head.len()).min(chunk.len());
        let (first, rest) = chunk.split_at(room);
        head.extend_from_slice(first);
        tail.extend(rest);
        if tail.len() > cap {
            let excess = tail.len() - cap;
            tail.drain(..excess);
            dropped += excess;
        }
    }
    if dropped > 0 {
        head.extend_from_slice(format!("\n[{dropped} bytes cut]\n").as_bytes());
    }
    head.extend(tail);
    head
}
