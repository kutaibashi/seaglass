//! Text on its way to the clipboard.

/// Where a copied text comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// The person had selected it.
    #[default]
    Selection,
    /// The program wrote it.
    Program,
    /// It is what the last command printed. Empty when there is none.
    LastOutput,
    /// It is all that the session holds.
    Everything,
}

/// Something to put on the clipboard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copied {
    /// The exact text.
    pub text: String,
    /// Who asked for it.
    pub origin: Origin,
}

/// Whether the text holds signs that nobody sees but that turn the order of
/// letters around.
#[must_use]
pub fn has_hidden_controls(text: &str) -> bool {
    text.contains(is_hidden_control)
}

pub(crate) fn is_hidden_control(letter: char) -> bool {
    matches!(letter, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// The text with each hidden direction control written out, as in `<U+202E>`.
#[must_use]
pub fn safe_copy(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for letter in text.chars() {
        if is_hidden_control(letter) {
            safe.push_str(&format!("<U+{:04X}>", u32::from(letter)));
        } else {
            safe.push(letter);
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_controls_are_written_out() {
        let trick = "report\u{202E}fdp.exe";
        assert!(has_hidden_controls(trick));
        assert_eq!(safe_copy(trick), "report<U+202E>fdp.exe");
        assert_eq!(
            safe_copy("\u{061C}\u{200F}\u{2069}"),
            "<U+061C><U+200F><U+2069>"
        );
    }

    #[test]
    fn ordinary_text_stays() {
        // The joiner shapes Persian words and hides nothing.
        let text = "می\u{200C}خواهم مرحبا\n\tok";
        assert!(!has_hidden_controls(text));
        assert_eq!(safe_copy(text), text);
    }
}
