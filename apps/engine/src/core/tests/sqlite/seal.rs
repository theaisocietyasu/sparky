//! Sealed memory text opens with its nonce and key and nothing else.

use super::seal;
use crate::stores::sqlite::Seal;
use crate::stores::sqlite::seal::Sealed;

#[test]
fn sealed_text_opens_with_its_nonce_and_not_with_another_key() {
    let Ok(sealed) = seal().seal("the note", "my student id is 1234") else {
        unreachable!("the cipher seals")
    };
    assert_ne!(sealed.bytes, b"my student id is 1234");
    assert_eq!(
        seal().open(&sealed).as_deref(),
        Some("my student id is 1234")
    );
    assert_eq!(Seal::new(&[8; 32]).open(&sealed), None);
    let short_nonce = Sealed {
        nonce: sealed.nonce[1..].to_vec(),
        ..sealed
    };
    assert_eq!(seal().open(&short_nonce), None);
}
