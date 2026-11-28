use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(test))]
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::*;

pub(super) const PAYLOAD_PREFIX: &str = "<!--texcel-payload:";

pub(super) const PAYLOAD_SUFFIX: &str = "-->";

pub(super) static NEXT_OWNER_ID: AtomicU64 = AtomicU64::new(1);

/// The mark of the clipboard data this process wrote last. The clipboard is one per process
/// in the app; tests each have their own clipboard (see `native`), and so their own mark.
#[cfg(not(test))]
pub(super) static OWNED_PAYLOAD: OnceLock<Mutex<Option<OwnedPayloadMark>>> = OnceLock::new();

#[cfg(test)]
thread_local! {
    /// The mark of the data the test on this thread wrote last to its own clipboard.
    static OWNED_PAYLOAD: std::cell::RefCell<Option<OwnedPayloadMark>> =
        const { std::cell::RefCell::new(None) };
}

#[derive(Clone, Debug)]
pub(super) struct OwnedPayloadMark {
    pub(super) owner_id: String,
    /// Digest of the embedded payload text. The surrounding HTML is not compared, because
    /// the OS may add its own header when the HTML is read back (macOS does).
    pub(super) payload_digest: [u8; 32],
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(super) struct InternalPayload {
    pub(super) version: u8,
    pub(super) owner_id: String,
    pub(super) text: String,
    pub(super) ranges: Vec<Vec<Vec<ClipboardCell>>>,
    /// Zero-based row and column of each range's top-left source cell.
    #[serde(default)]
    pub(super) origins: Vec<[usize; 2]>,
}

/// Returns the encoded payload text embedded in Texcel's clipboard HTML.
fn encoded_payload(html: &str) -> Option<&str> {
    let start = html.find(PAYLOAD_PREFIX)? + PAYLOAD_PREFIX.len();
    let end = html[start..].find(PAYLOAD_SUFFIX)? + start;
    Some(&html[start..end])
}

/// Returns the digest that identifies the payload embedded in `html`.
pub(super) fn payload_digest(html: &str) -> Option<[u8; 32]> {
    encoded_payload(html).map(|encoded| Sha256::digest(encoded.as_bytes()).into())
}

/// Reads Texcel-owned clipboard data from the system clipboard.
pub(super) fn read_internal_payload(html: &str) -> Option<InternalPayload> {
    let encoded = encoded_payload(html)?;
    if encoded.len() > MAX_CLIPBOARD_BYTES {
        return None;
    }
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded).ok()?;
    if bytes.len() > MAX_CLIPBOARD_BYTES {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// Creates the next unique clipboard owner ID.
pub(super) fn next_owner_id() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = NEXT_OWNER_ID.fetch_add(1, Ordering::Relaxed);
    format!("{timestamp:x}-{sequence:x}")
}

/// Checks whether an owner ID is valid and current.
pub(super) fn valid_owner_id(owner_id: &str) -> bool {
    !owner_id.is_empty()
        && owner_id.len() <= 128
        && owner_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Stores clipboard data and its ownership marker.
#[cfg(not(test))]
pub(super) fn set_owned_payload(mark: Option<OwnedPayloadMark>) {
    if let Ok(mut current) = OWNED_PAYLOAD.get_or_init(|| Mutex::new(None)).lock() {
        *current = mark;
    }
}

/// Returns the mark of the clipboard data this process wrote last.
#[cfg(not(test))]
pub(super) fn current_owned_payload() -> Option<OwnedPayloadMark> {
    OWNED_PAYLOAD
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|current| current.clone())
}

/// Stores the mark of the data this test wrote to its own clipboard.
#[cfg(test)]
pub(super) fn set_owned_payload(mark: Option<OwnedPayloadMark>) {
    OWNED_PAYLOAD.with_borrow_mut(|current| *current = mark);
}

/// Returns the mark of the data this test wrote to its own clipboard.
#[cfg(test)]
pub(super) fn current_owned_payload() -> Option<OwnedPayloadMark> {
    OWNED_PAYLOAD.with_borrow(Clone::clone)
}

/// Returns the owner ID for the current HTML clipboard payload.
pub(super) fn owned_html_owner_id(html: &str) -> Option<String> {
    let current = current_owned_payload()?;
    owned_html_owner_id_for_mark(html, &current)
}

/// Returns an owner ID only when the embedded payload is the one this process wrote.
pub(super) fn owned_html_owner_id_for_mark(html: &str, mark: &OwnedPayloadMark) -> Option<String> {
    (payload_digest(html)? == mark.payload_digest).then(|| mark.owner_id.clone())
}
