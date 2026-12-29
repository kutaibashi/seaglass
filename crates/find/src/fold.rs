//! How letters are matched.

use std::ops::Range;

use arabic::letters::is_mark;
use memchr::memmem;

/// A text with only what counts for finding it: small letters, one kind of
/// alef, kaf and yeh, and no vowel marks or stretching.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folded {
    /// What is left.
    pub text: String,
    /// For each byte of it, where its letter stands in the original.
    places: Vec<u32>,
    length: usize,
}

impl Folded {
    /// Folds a text.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let mut folded = Self {
            text: String::with_capacity(text.len()),
            places: Vec::with_capacity(text.len()),
            length: text.len(),
        };
        for (place, letter) in text.char_indices() {
            let place = u32::try_from(place).unwrap_or(u32::MAX);
            small(letter, |letter| {
                folded.text.push(letter);
                folded.places.resize(folded.text.len(), place);
            });
        }
        folded
    }

    /// Where a part of the folded text stands in the original, with the marks
    /// that belong to its letters.
    #[must_use]
    pub fn back(&self, part: Range<usize>) -> Range<usize> {
        let place = |at: usize| self.places.get(at).map_or(self.length, |at| *at as usize);
        place(part.start)..place(part.end)
    }
}

/// The same as [`Folded`], without the way back.
#[must_use]
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for letter in text.chars() {
        small(letter, |letter| folded.push(letter));
    }
    folded
}

/// Gives the letters that one letter counts as: mostly one, for marks none.
fn small(letter: char, mut take: impl FnMut(char)) {
    match letter {
        ' '..='@' => take(letter),
        'A'..='z' => take(letter.to_ascii_lowercase()),
        'أ' | 'إ' | 'آ' | 'ٱ' => take('ا'),
        'ک' => take('ك'),
        'ی' => take('ي'),
        // Stretching, and signs that only steer the direction.
        'ـ' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => {}
        _ if is_mark(letter) => {}
        _ => letter
            .to_lowercase()
            .filter(|letter| !is_mark(*letter))
            .for_each(take),
    }
}

/// Words that must stand together, as in a search inside one text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phrase(String);

impl Phrase {
    /// `None` when nothing was typed that could be found.
    #[must_use]
    pub fn new(typed: &str) -> Option<Self> {
        let folded = fold(typed.trim());
        (!folded.is_empty()).then_some(Self(folded))
    }

    /// Every place where a text fits, one after the other.
    #[must_use]
    pub fn places(&self, text: &str) -> Vec<Range<usize>> {
        let folded = Folded::new(text);
        memmem::find_iter(folded.text.as_bytes(), self.0.as_bytes())
            .map(|at| folded.back(at..at + self.0.len()))
            .collect()
    }
}

/// How well something fits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// Every word is there as it was typed.
    Exact,
    /// Every word is there, spelled another way.
    Folded,
}

/// What a person looks for: words that must all be there, in any order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// Each as it was typed, and folded.
    words: Vec<(String, String)>,
}

impl Wanted {
    /// `None` when nothing was typed that could be found.
    #[must_use]
    pub fn new(typed: &str) -> Option<Self> {
        let words: Vec<_> = (typed.split_whitespace())
            .map(|word| (word.to_owned(), fold(word)))
            .filter(|(_, folded)| !folded.is_empty())
            .collect();
        (!words.is_empty()).then_some(Self { words })
    }

    /// Whether a text fits, and how well. `folded` is the same text, folded.
    #[must_use]
    pub fn rank(&self, text: &str, folded: &str) -> Option<Rank> {
        let has = |text: &str, word: &str| memmem::find(text.as_bytes(), word.as_bytes()).is_some();
        // What is not there folded is not there at all.
        if !self.words.iter().all(|(_, word)| has(folded, word)) {
            return None;
        }
        let exact = self.words.iter().all(|(word, _)| has(text, word));
        Some(if exact { Rank::Exact } else { Rank::Folded })
    }

    /// How many of the words are in a text.
    pub(crate) fn count(&self, text: &str) -> usize {
        let folded = fold(text);
        let has = |word: &str| memmem::find(folded.as_bytes(), word.as_bytes()).is_some();
        self.words.iter().filter(|(_, word)| has(word)).count()
    }

    /// The parts of a text that fit, in order and apart from each other.
    #[must_use]
    pub fn marks(&self, text: &str) -> Vec<Range<usize>> {
        let folded = Folded::new(text);
        let mut parts = Vec::new();
        for (_, word) in &self.words {
            let step = word.chars().next().map_or(1, char::len_utf8);
            let mut from = 0;
            while let Some(at) = memmem::find(&folded.text.as_bytes()[from..], word.as_bytes()) {
                parts.push(from + at..from + at + word.len());
                from += at + step;
            }
        }
        parts.sort_unstable_by_key(|part| part.start);
        let mut marks: Vec<Range<usize>> = Vec::with_capacity(parts.len());
        for part in parts {
            match marks.last_mut().filter(|last| part.start < last.end) {
                Some(last) => last.end = last.end.max(part.end),
                None => marks.push(part),
            }
        }
        marks.into_iter().map(|part| folded.back(part)).collect()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_phrase_is_found_wherever_it_stands() {
        let places = |typed: &str, text: &str| -> Vec<String> {
            let phrase = super::Phrase::new(typed).expect("a phrase");
            let places = phrase.places(text).into_iter();
            places.map(|place| text[place].to_owned()).collect()
        };
        assert_eq!(
            places(" ملف احمد ", "ملف أَحمد وملفّ أحمد"),
            ["ملف أَحمد", "ملفّ أحمد"]
        );
        assert_eq!(places("احمد ملف", "ملف أحمد"), [""; 0]);
        assert_eq!(places("aa", "aaaAA"), ["aa", "aA"]);
        assert_eq!(super::Phrase::new(" \u{64b} "), None);
    }

    use super::*;

    fn rank(typed: &str, text: &str) -> Option<Rank> {
        Wanted::new(typed)?.rank(text, &Folded::new(text).text)
    }

    fn marked<'a>(typed: &str, text: &'a str) -> Vec<&'a str> {
        let marks = Wanted::new(typed).map(|wanted| wanted.marks(text));
        let marks = marks.unwrap_or_default().into_iter();
        marks.map(|part| &text[part]).collect()
    }

    #[test]
    fn spellings_of_one_word_find_each_other() {
        for (typed, text) in [
            ("أحمد", "قال احمد"),
            ("احمد", "قال إحمد"),
            ("أحمد", "قال آحمد"),
            ("كتاب", "هذا کتاب"),
            ("کتاب", "هذا كتاب"),
            ("كتاب", "كِتَـابٌ"),
            ("كِتَابٌ", "كتاب"),
            ("علي", "علی"),
            ("readme", "the README.md"),
            ("ÉCOLE", "école"),
        ] {
            assert_eq!(rank(typed, text), Some(Rank::Folded), "{typed} in {text}");
        }
        assert_eq!(rank("أحمد", "قال أحمد"), Some(Rank::Exact));
        assert_eq!(rank("README", "README.md"), Some(Rank::Exact));
    }

    #[test]
    fn other_letters_stay_apart() {
        for (typed, text) in [
            ("مدرسة", "مدرسه"),
            ("على", "علي"),
            ("سؤال", "سوال"),
            ("كتاب", "كتب"),
        ] {
            assert_eq!(rank(typed, text), None, "{typed} in {text}");
        }
    }

    #[test]
    fn all_words_must_be_there_in_any_order() {
        let text = "أصلح أسماء الملفات في ArticleBody.astro";
        assert_eq!(rank("astro الملفات", text), Some(Rank::Exact));
        assert_eq!(rank("astro اسماء", text), Some(Rank::Folded));
        assert_eq!(rank("astro مفقود", text), None);
        assert_eq!(Wanted::new("  \t "), None);
        // Marks alone are nothing to look for.
        assert_eq!(Wanted::new("\u{64E}ـ"), None);
        assert!(Rank::Exact < Rank::Folded);
    }

    #[test]
    fn marks_cover_whole_letters_of_the_original() {
        assert_eq!(marked("كتاب", "في كِتَـابٌ جديد"), ["كِتَـابٌ"]);
        assert_eq!(marked("a", "banana"), ["a", "a", "a"]);
        assert_eq!(marked("ana nan", "banana"), ["anana"]);
        assert_eq!(marked("x", "banana"), [""; 0]);
        // A letter that becomes two when it is made small.
        assert_eq!(marked("st", "İst"), ["st"]);
    }

    #[test]
    fn going_back_never_cuts_a_letter() {
        let text = "İ كِتَـابٌ é👩‍💻 آ لا ﷺ e\u{301}x";
        let folded = Folded::new(text);
        let bounds: Vec<usize> = (0..=folded.text.len())
            .filter(|at| folded.text.is_char_boundary(*at))
            .collect();
        for (index, from) in bounds.iter().enumerate() {
            for to in &bounds[index..] {
                let part = folded.back(*from..*to);
                assert!(text.get(part.clone()).is_some(), "{from}..{to}: {part:?}");
            }
        }
        assert_eq!(folded.back(0..folded.text.len()), 0..text.len());
    }
}
