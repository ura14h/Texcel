//! The one place that reads and writes the clipboard itself. The app uses the operating
//! system's clipboard through arboard. Tests each use their own clipboard on their own thread,
//! so tests running at once never read one another's copies, and running them leaves the
//! developer's clipboard alone. Everything above this layer runs the same in both.

use super::ClipboardError;

/// Builds the error for a clipboard step that failed, keeping the platform's reason.
#[cfg(not(test))]
fn clipboard_error(key: &str, error: impl std::fmt::Display) -> ClipboardError {
    ClipboardError(crate::i18n::Message::new(key).with_text("detail", error))
}

/// Puts HTML and its plain text on the clipboard together.
#[cfg(not(test))]
pub(super) fn write_html(html: &str, text: &str) -> Result<(), ClipboardError> {
    arboard::Clipboard::new()
        .map_err(|error| clipboard_error("status-clipboard-open-failed", error))?
        .set_html(html.to_owned(), Some(text.to_owned()))
        .map_err(|error| clipboard_error("status-clipboard-copy-failed", error))
}

/// Puts plain text alone on the clipboard.
#[cfg(not(test))]
pub(super) fn write_text(text: &str) -> Result<(), ClipboardError> {
    arboard::Clipboard::new()
        .map_err(|error| clipboard_error("status-clipboard-open-failed", error))?
        .set_text(text.to_owned())
        .map_err(|error| clipboard_error("status-clipboard-copy-failed", error))
}

/// Reads the clipboard's plain text.
#[cfg(not(test))]
pub(super) fn read_text() -> Result<String, ClipboardError> {
    arboard::Clipboard::new()
        .map_err(|error| clipboard_error("status-clipboard-open-failed", error))?
        .get_text()
        .map_err(|error| clipboard_error("status-clipboard-read-failed", error))
}

/// Reads the clipboard's plain text and HTML from one look at the clipboard.
#[cfg(not(test))]
pub(super) fn read_text_and_html() -> Option<(String, String)> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    let text = clipboard.get_text().ok()?;
    let html = clipboard.get().html().ok()?;
    Some((text, html))
}

/// What a test's clipboard holds: plain text, with HTML when HTML was copied.
#[cfg(test)]
#[derive(Default)]
struct TestClipboard {
    text: Option<String>,
    html: Option<String>,
}

#[cfg(test)]
thread_local! {
    /// The clipboard of the test running on this thread.
    static TEST_CLIPBOARD: std::cell::RefCell<TestClipboard> =
        std::cell::RefCell::new(TestClipboard::default());
}

/// Puts HTML and its plain text on this test's clipboard.
#[cfg(test)]
pub(super) fn write_html(html: &str, text: &str) -> Result<(), ClipboardError> {
    TEST_CLIPBOARD.with_borrow_mut(|clipboard| {
        clipboard.text = Some(text.to_owned());
        clipboard.html = Some(html.to_owned());
    });
    Ok(())
}

/// Puts plain text alone on this test's clipboard.
#[cfg(test)]
pub(super) fn write_text(text: &str) -> Result<(), ClipboardError> {
    TEST_CLIPBOARD.with_borrow_mut(|clipboard| {
        clipboard.text = Some(text.to_owned());
        clipboard.html = None;
    });
    Ok(())
}

/// Reads this test's clipboard text; an empty clipboard fails like an empty system one.
#[cfg(test)]
pub(super) fn read_text() -> Result<String, ClipboardError> {
    TEST_CLIPBOARD
        .with_borrow(|clipboard| clipboard.text.clone())
        .ok_or_else(|| {
            ClipboardError(
                crate::i18n::Message::new("status-clipboard-read-failed")
                    .with_text("detail", "empty"),
            )
        })
}

/// Reads this test's clipboard text and HTML.
#[cfg(test)]
pub(super) fn read_text_and_html() -> Option<(String, String)> {
    TEST_CLIPBOARD.with_borrow(|clipboard| clipboard.text.clone().zip(clipboard.html.clone()))
}
