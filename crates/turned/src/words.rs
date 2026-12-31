//! Tells by the words whether a text was turned around.

/// What the words say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sign {
    /// They stand as they are read.
    InOrder,
    /// They stand the other way around.
    Turned,
    /// They could be either.
    Unclear,
}

/// Some letters stand only at one end of an Arabic word.
pub(crate) fn turned(texts: &[&str]) -> Sign {
    let mut score = 0;
    for word in arabic_words(texts).filter(|word| word.len() > 1) {
        let (first, last) = (word[0], word[word.len() - 1]);
        let only_last = |letter: char| matches!(letter, 'ة' | 'ى');
        score += i32::from(only_last(first)) * 2 - i32::from(only_last(last)) * 2;
        if word.len() > 3 {
            score +=
                i32::from(word.ends_with(&['ل', 'ا'])) - i32::from(word.starts_with(&['ا', 'ل']));
        }
    }
    match score {
        1.. => Sign::Turned,
        0 => Sign::Unclear,
        _ => Sign::InOrder,
    }
}

/// How many words are Arabic, and how many Latin.
pub(crate) fn count(texts: &[&str]) -> (usize, usize) {
    let is_latin =
        |text: &&str| text.starts_with(char::is_alphabetic) && !text.starts_with(is_arabic);
    let latin = texts
        .split(|text| !is_latin(text))
        .filter(|word| !word.is_empty());
    (arabic_words(texts).count(), latin.count())
}

fn arabic_words(texts: &[&str]) -> impl Iterator<Item = Vec<char>> {
    texts
        .split(|text| !text.starts_with(is_arabic))
        .filter(|word| !word.is_empty())
        .map(|word| word.iter().filter_map(|text| text.chars().next()).collect())
}

fn is_arabic(letter: char) -> bool {
    matches!(letter, '\u{0620}'..='\u{064A}' | '\u{066E}'..='\u{06D3}' | '\u{0750}'..='\u{077F}' | '\u{0590}'..='\u{05FF}')
}
