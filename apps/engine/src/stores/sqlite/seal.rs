//! XChaCha20-Poly1305 sealing of sensitive memory text.

// encryption for the private stuff. if somebody gets the db file, they see random bytes without
// the key.
// the nonce is random for every text, so the same text twice gives two different results. it
// doesnt have to be secret, it just must never repeat, and with 24 random bytes it wont.
// the poly1305 half is a checksum with a key: change one byte and it refuses to open, instead of
// giving you garbage.

use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use sqlx::Row as _;
use sqlx::sqlite::SqliteRow;

use crate::core::types::store::StoreError;

/// Length of an XChaCha20 nonce in bytes.
const NONCE_BYTES: usize = 24;

/// One sealed text, as its two columns hold it.
pub struct Sealed {
    /// The random number it was sealed with.
    pub nonce: Vec<u8>,
    /// The unreadable bytes.
    pub bytes: Vec<u8>,
}

impl Sealed {
    /// The nonce and sealed columns of a row.
    pub(super) fn read(row: &SqliteRow) -> Result<Self, StoreError> {
        Ok(Self {
            nonce: row.try_get("nonce")?,
            bytes: row.try_get("sealed")?,
        })
    }
}

/// Seals and opens memory text with one key.
#[derive(Clone)]
pub struct Seal {
    cipher: XChaCha20Poly1305,
}

impl Seal {
    /// A seal over a 32-byte key.
    pub fn new(key: &[u8; 32]) -> Self {
        Self {
            cipher: XChaCha20Poly1305::new(&Key::from(*key)),
        }
    }

    /// The text sealed. what names it in the error, when the cipher refuses.
    pub fn seal(&self, what: &str, text: &str) -> Result<Sealed, StoreError> {
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let bytes = self
            .cipher
            .encrypt(&nonce, text.as_bytes())
            .map_err(|_| StoreError::Database(format!("{what} could not be sealed")))?;
        Ok(Sealed {
            nonce: nonce.to_vec(),
            bytes,
        })
    }

    /// The text back in clear, or None if the nonce, the key or the bytes do not match.
    pub fn open(&self, sealed: &Sealed) -> Option<String> {
        let nonce: [u8; NONCE_BYTES] = sealed.nonce.as_slice().try_into().ok()?;
        let plain = self
            .cipher
            .decrypt(&XNonce::from(nonce), sealed.bytes.as_slice())
            .ok()?;
        String::from_utf8(plain).ok()
    }
}
