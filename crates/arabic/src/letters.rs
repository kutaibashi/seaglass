//! What single letters are.

use unicode_normalization::char::is_combining_mark;

/// Which way a letter's script runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Script {
    /// Right to left: Arabic, Persian, Hebrew and others.
    Rtl,
    /// Any other script.
    Other,
    /// Digits, marks, punctuation and signs, which have no direction to decide by.
    None,
}

/// The script of one letter.
#[must_use]
pub fn script(letter: char) -> Script {
    if !letter.is_alphabetic() || is_mark(letter) {
        return Script::None;
    }
    match letter {
        '\u{590}'..='\u{8FF}'
        | '\u{FB1D}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFC}'
        | '\u{10800}'..='\u{10FFF}'
        | '\u{1E800}'..='\u{1EFFF}' => Script::Rtl,
        _ => Script::Other,
    }
}

/// Whether this belongs to the letter before it, like a vowel mark.
#[must_use]
pub fn is_mark(letter: char) -> bool {
    is_combining_mark(letter) || matches!(letter, '\u{200C}' | '\u{200D}')
}

/// Arabic, Persian and Western digits.
#[must_use]
pub fn is_digit(letter: char) -> bool {
    letter.is_ascii_digit() || matches!(letter, '\u{660}'..='\u{669}' | '\u{6F0}'..='\u{6F9}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_scripts() {
        for letter in "بـگیשא\u{FE91}ﻼ".chars() {
            assert_eq!(script(letter), Script::Rtl, "{letter:?}");
        }
        for letter in "aÉя界ñ".chars() {
            assert_eq!(script(letter), Script::Other, "{letter:?}");
        }
        for letter in "0٣۴ ،؟.-\u{64E}\u{651}\u{200D}│●📦%".chars() {
            assert_eq!(script(letter), Script::None, "{letter:?}");
        }
    }
}
