//! The selection of the frontmost app, read through Accessibility (spec 151, R-1, R-6, R-9,
//! R-18, R-19; design.md, "macOS: reading the selection"). Read only: no clipboard, no
//! keystroke. The Cmd+C fallback is the clipboard inserter's (`paste.rs`).
//!
//! Every AX call goes through the frontmost app's own element with a 100 ms messaging timeout,
//! so a hung app gives `Unknown` instead of holding the edit for about 6 s. Nothing is
//! registered and no thread is kept: each call is one chain of reads (R-32).

use hyperme_core::traits::{Focus, FocusId, Probe, Selection};

use crate::ax::{
    self, attribute_or_error, hash, is_secure, secure_input, selected_range, settable,
    string_attribute,
};
use crate::paste::macos::frontmost;

/// How long one AX message may take before the app counts as not answering.
const TIMEOUT_S: f32 = 0.1;

/// Roles whose text is never edited in place: selected text on a web page or a label.
const READ_ONLY_ROLES: &[&str] = &["AXStaticText", "AXWebArea", "AXHeading", "AXLink"];

/// Roles that hold editable text when their value can be set.
const TEXT_ROLES: &[&str] = &["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"];

/// R-19: whether a focused element is known to be read-only, from its role and whether its
/// value can be set. An element whose role says nothing is not called read-only: a wrong "no"
/// would only show a card, but a wrong "yes" is avoided by pasting, which the app ignores.
pub fn read_only(role: Option<&str>, value_settable: Option<bool>) -> bool {
    match role {
        Some(role) if READ_ONLY_ROLES.contains(&role) => true,
        Some(role) if TEXT_ROLES.contains(&role) => value_settable == Some(false),
        _ => false,
    }
}

/// The focused element of the frontmost app, with a timeout set on it.
fn focused(pid: i32) -> Result<ax::Owned, i32> {
    let app = ax::application(pid, TIMEOUT_S);
    let element = attribute_or_error(app.0, "AXFocusedUIElement")?;
    ax::set_timeout(element.0, TIMEOUT_S);
    Ok(element)
}

/// Accessibility selection reader for macOS.
#[derive(Debug, Default, Clone, Copy)]
pub struct MacSelection;

impl Selection for MacSelection {
    fn probe(&self) -> Probe {
        // R-9: secure input on means a password field may have focus: read nothing.
        if secure_input() {
            return Probe::Secure;
        }
        let Some((pid, _)) = frontmost() else {
            return Probe::Unknown { pid: None };
        };
        let unknown = Probe::Unknown { pid: Some(pid) };
        let Ok(element) = focused(pid) else {
            return unknown;
        };
        if is_secure(element.0) {
            return Probe::Secure;
        }
        match selected_range(element.0) {
            None => unknown,
            Some((_, 0)) => Probe::Empty,
            Some(_) => match string_attribute(element.0, "AXSelectedText") {
                Some(text) if !text.is_empty() => Probe::Text {
                    text,
                    focus: FocusId {
                        pid,
                        element: hash(element.0),
                    },
                },
                // The range says text is selected, but the app does not give it.
                _ => unknown,
            },
        }
    }

    fn still_focused(&self, probe: &Probe) -> Focus {
        let front = frontmost().map(|(pid, _)| pid);
        match probe {
            Probe::Text { text, focus } => {
                if front != Some(focus.pid) {
                    return Focus::Moved;
                }
                let Ok(element) = focused(focus.pid) else {
                    return Focus::Moved;
                };
                if hash(element.0) != focus.element
                    || string_attribute(element.0, "AXSelectedText").as_deref()
                        != Some(text.as_str())
                {
                    return Focus::Moved;
                }
                let role = string_attribute(element.0, "AXRole");
                if read_only(role.as_deref(), settable(element.0, "AXValue")) {
                    Focus::ReadOnly
                } else {
                    Focus::Same
                }
            }
            Probe::Unknown { pid: Some(pid) } if front == Some(*pid) => Focus::CannotTell,
            _ => Focus::Moved,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 151, R-19: web pages and labels are read-only; a text field is read-only only when
    /// its value cannot be set; an unknown role is not called read-only.
    #[test]
    fn read_only_follows_the_role_and_whether_the_value_can_be_set() {
        assert!(read_only(Some("AXWebArea"), None));
        assert!(read_only(Some("AXStaticText"), Some(true)));
        assert!(read_only(Some("AXTextArea"), Some(false)));
        assert!(!read_only(Some("AXTextArea"), Some(true)));
        assert!(!read_only(Some("AXTextField"), None));
        assert!(!read_only(Some("AXGroup"), Some(false)));
        assert!(!read_only(None, None));
    }
}
