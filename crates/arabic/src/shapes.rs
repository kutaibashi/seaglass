//! Undoes the ready-made letter shapes some programs send.
//!
//! Vim and nvim shape Arabic themselves: they send U+FE91 instead of `ب`.
//! Fonts for reading have better shapes, and copied text should hold letters.

use std::borrow::Cow;

use unicode_normalization::char::decompose_compatible;

/// `text` with ready-made Arabic shapes turned back into letters. Signs that
/// are words of their own, such as U+FDFA, stay.
#[must_use]
pub fn undo_fixed_shapes(text: &str) -> Cow<'_, str> {
    if !text.chars().any(is_fixed_shape) {
        return Cow::Borrowed(text);
    }
    let mut letters = String::with_capacity(text.len());
    for sent in text.chars() {
        if is_fixed_shape(sent) {
            decompose_compatible(sent, |letter| letters.push(letter));
        } else {
            letters.push(sent);
        }
    }
    Cow::Owned(letters)
}

/// Whether this is a letter, or letters joined, in one ready-made shape.
fn is_fixed_shape(sent: char) -> bool {
    // U+FDF0 to U+FDFF hold whole words, such as the honorific signs.
    if !matches!(sent, '\u{FB50}'..='\u{FDEF}' | '\u{FE70}'..='\u{FEFC}') {
        return false;
    }
    let mut arabic = true;
    let mut same = false;
    decompose_compatible(sent, |letter| {
        arabic &= matches!(letter, '\u{600}'..='\u{6FF}');
        same = letter == sent;
    });
    arabic && !same
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vims_lam_alef_becomes_two_letters() {
        assert_eq!(undo_fixed_shapes("\u{FE91}\u{FEFC}\u{FEA9}"), "بلاد");
    }

    #[test]
    fn ordinary_text_is_untouched() {
        let text = "بلاد ok ½ ﬁ";
        assert!(matches!(undo_fixed_shapes(text), Cow::Borrowed(same) if same == text));
    }

    #[test]
    fn arabic_honorific_signs_are_kept() {
        for sign in ["\u{FDFA}", "\u{FDF2}", "\u{FDFD}", "\u{FD3E}"] {
            assert_eq!(undo_fixed_shapes(sign), sign);
        }
    }

    #[test]
    fn a_mark_drawn_on_a_blank_stays_as_it_is() {
        // Its letters would be a blank and a mark.
        assert_eq!(undo_fixed_shapes("\u{FE76}"), "\u{FE76}");
    }
}
