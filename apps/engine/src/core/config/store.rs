//! Where the engine keeps conversations, memories and pending actions, and what it remembers.

use secrecy::SecretString;
use serde::Deserialize;

use super::ConfigError;
use super::text::{KEY_BYTES, decode_key};

/// The local SQLite store and its backups.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Store {
    /// Path of the SQLite file. The parent folder is created at boot.
    pub path: String,
    /// Pool size.
    pub max_connections: u32,
    /// How long a write waits on a lock, in milliseconds.
    pub busy_timeout_ms: u64,
    /// Folder for backup copies. Empty turns backups off.
    pub backup_dir: String,
    /// Hours between backup copies.
    pub backup_every_hours: u64,
    /// Newest backup copies kept.
    pub backups_kept: usize,
    /// Hours between prunes of expired tasks, settled confirmations and idle conversations.
    pub prune_every_hours: u64,
    /// A conversation idle this many days is deleted with its messages. 0 keeps every one.
    pub conversation_idle_days: u32,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            path: ".sparky/sparky.db".into(),
            max_connections: 4,
            busy_timeout_ms: 5000,
            backup_dir: String::new(),
            backup_every_hours: 24,
            backups_kept: 7,
            prune_every_hours: 24,
            conversation_idle_days: 0,
        }
    }
}

/// What Sparky remembers about a student, and the key that seals sensitive memories at rest.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct MemorySettings {
    /// Base64 of 32 random bytes, from SPARKY_MEMORY__KEY.
    pub key: Option<SecretString>,
    /// Register the remember and forget_memory tools.
    pub tools: bool,
    /// Memories kept per student; at the cap the oldest fact goes first.
    pub max_per_user: usize,
    /// Longest memory, in characters.
    pub max_chars: usize,
    /// A task due within this many days is recalled first.
    pub task_soon_days: i64,
    /// Lowercase fragments that make remember refuse the text.
    pub refuse_terms: Vec<String>,
    /// Lowercase fragments that make remember seal the text.
    pub sensitive_terms: Vec<String>,
    /// Wall-clock budget for one /memories/list or /memories/forget call.
    pub request_timeout_secs: u64,
}

impl Default for MemorySettings {
    fn default() -> Self {
        let terms = |terms: &[&str]| terms.iter().map(|term| (*term).to_owned()).collect();
        Self {
            key: None,
            tools: true,
            max_per_user: 50,
            max_chars: 200,
            task_soon_days: 7,
            refuse_terms: terms(&["password", "passcode", "ssn", "gpa", "grade", "diagnos"]),
            sensitive_terms: terms(&["address", "phone", "birthday"]),
            request_timeout_secs: 30,
        }
    }
}

impl MemorySettings {
    /// The key memories are sealed with, or why it is unusable.
    pub fn decode_key(&self) -> Result<[u8; KEY_BYTES], ConfigError> {
        decode_key("SPARKY_MEMORY__KEY", self.key.as_ref())
    }
}
