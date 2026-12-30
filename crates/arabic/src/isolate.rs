//! Finds the parts of a text that keep an order of their own: code inside an
//! Arabic text, and Arabic inside a line that starts at the left.

use std::ops::Range;

use crate::letters::{Script, is_digit, is_mark, script};
use crate::words::{Word, WordKind, words};

const ISOLATE: char = '\u{2066}';
const END_OF_ISOLATE: char = '\u{2069}';
const LEFT_TO_RIGHT: char = '\u{200E}';

/// The direction marks a right-to-left text needs so that code and numbers in
/// it keep their order. Each stands before the byte given with it.
#[must_use]
pub fn isolates(text: &str) -> Vec<(usize, char)> {
    let words = words(text);
    let mut marks = Vec::new();
    let mut rest = &words[..];
    while let Some(first) = rest.iter().position(|word| is_foreign(text, word)) {
        rest = &rest[first..];
        let length = rest
            .windows(2)
            .take_while(|pair| is_foreign(text, &pair[1]) && goes_on(text, &pair[0], &pair[1]))
            .count()
            + 1;
        let (run, after) = rest.split_at(length);
        isolate_run(text, run, &mut marks);
        rest = after;
    }
    marks
}

/// Whether a word belongs to a command or an English phrase.
fn is_foreign(text: &str, word: &Word) -> bool {
    match word.kind {
        WordKind::Counted(Script::Other) | WordKind::Code | WordKind::Number => true,
        // `|` and `&&` join commands, a dash joins sentences.
        WordKind::Other => {
            let word = &text[word.range.clone()];
            word.is_ascii() && word != "-"
        }
        _ => false,
    }
}

/// Whether only blanks, or the quote that opens the next word, lie between. After
/// a name, "and" begins another one, even if it could be the first letter of it.
fn goes_on(text: &str, word: &Word, next: &Word) -> bool {
    let another = word.kind == WordKind::Code
        && !text[word.range.clone()].starts_with('-')
        && text[next.range.clone()].starts_with('و');
    !another
        && text[word.range.end..next.range.start]
            .chars()
            .all(|c| c.is_whitespace() || c == '"' || c == '\'')
}

/// Whether a word would be torn apart by the Arabic around it.
fn is_fragile(text: &str, word: &Word) -> bool {
    let word_text = &text[word.range.clone()];
    match word.kind {
        WordKind::Code => true,
        // Arabic digits already run the way Arabic expects.
        WordKind::Number => {
            word_text.contains(|c: char| c.is_ascii_digit()) && !word_text.chars().all(is_digit)
        }
        _ => false,
    }
}

fn isolate_run(text: &str, run: &[Word], marks: &mut Vec<(usize, char)>) {
    // Numbers at the edges count Arabic things, except after an option, or with
    // a sign after a name: Image #1.
    let is_number = |word: &Word| word.kind == WordKind::Number;
    let is_option = |word: &Word| text[word.range.clone()].starts_with('-');
    let is_name = |word: &Word| matches!(word.kind, WordKind::Counted(_) | WordKind::Code);
    let belongs = |word: &Word, before: &Word| {
        is_option(before) || (is_name(before) && text[word.range.clone()].starts_with('#'))
    };
    let mut start = 0;
    while start + 1 < run.len() && is_number(&run[start]) {
        start += 1;
    }
    let mut end = run.len();
    while end > start + 1
        && (run[end - 1].kind == WordKind::Other
            || (is_number(&run[end - 1]) && !belongs(&run[end - 1], &run[end - 2])))
    {
        end -= 1;
    }
    for word in &run[..start] {
        isolate_words(text, std::slice::from_ref(word), marks);
    }
    isolate_words(text, &run[start..end], marks);
    for word in &run[end..] {
        isolate_words(text, std::slice::from_ref(word), marks);
    }
}

fn isolate_words(text: &str, words: &[Word], marks: &mut Vec<(usize, char)>) {
    let ([first, ..], [.., last]) = (words, words) else {
        return;
    };
    if !words.iter().any(|word| is_fragile(text, word)) {
        return;
    }
    let start = with_name(text, first.range.start);
    let mut end = last.range.end;
    // A quote opened inside closes inside.
    if let Some(quote) = text[end..]
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\''))
        && text[start..end].matches(quote).count() % 2 == 1
    {
        end += quote.len_utf8();
    }
    marks.push((start, ISOLATE));
    // The Arabic parts of a path follow each other from left to right.
    let mut before = None;
    for (at, letter) in text[start..end].char_indices() {
        if script(letter) == Script::Rtl && before.is_some_and(|c| "/\\?&=#:@".contains(c)) {
            marks.push((start + at, LEFT_TO_RIGHT));
        }
        before = Some(letter);
    }
    marks.push((end, END_OF_ISOLATE));
}

/// Where a number with a sign begins, together with its name. The name is a word of
/// its own only when no Arabic letter is attached in front: و[Image #2].
fn with_name(text: &str, number: usize) -> usize {
    if !text[number..].starts_with('#') {
        return number;
    }
    let before = text[..number].trim_end();
    let name = before.trim_end_matches(|c: char| c.is_ascii_alphanumeric());
    if before[name.len()..].starts_with(|c: char| c.is_ascii_alphabetic()) {
        name.len()
    } else {
        number
    }
}

/// The right-to-left parts of a left-side text, in order. `right_quotes` are
/// quoted parts known to read from the right, whatever words they hold.
#[must_use]
pub fn islands(text: &str, right_quotes: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    for quote in right_quotes {
        let content = &text[quote.clone()];
        if !content.contains(|c| script(c) == Script::Rtl) {
            continue;
        }
        find_islands(text, at..quote.start, &mut found);
        let start = quote.end - content.trim_start().len();
        found.push(start..quote.start + content.trim_end().len());
        at = quote.end;
    }
    find_islands(text, at..text.len(), &mut found);
    found
}

fn find_islands(text: &str, within: Range<usize>, found: &mut Vec<Range<usize>>) {
    let offset = within.start;
    let text = &text[within];
    let pieces = arabic_pieces(text);
    let mut first = 0;
    while let Some(piece) = pieces.get(first) {
        let start = piece.start;
        let mut end = piece.end;
        let mut next = first + 1;
        for index in first + 1..pieces.len() {
            if !text[pieces[index - 1].end..pieces[index].start]
                .chars()
                .all(joins)
            {
                break;
            }
            // An island never holds only one of two brackets.
            if let Some(closed) = close_brackets(text, start..pieces[index].end) {
                end = closed;
                next = index + 1;
            }
        }
        end = with_numbers(text, end);
        found.push(offset + start..offset + end);
        first = next;
    }
}

/// Every run of right-to-left letters, with the digits that touch its end.
fn arabic_pieces(text: &str) -> Vec<Range<usize>> {
    let mut pieces: Vec<Range<usize>> = Vec::new();
    for (at, letter) in text.char_indices() {
        let end = at + letter.len_utf8();
        let touches = pieces.last().is_some_and(|piece| piece.end == at);
        let is_arabic = script(letter) == Script::Rtl;
        match pieces.last_mut() {
            Some(piece) if touches && (is_arabic || is_mark(letter) || is_digit(letter)) => {
                piece.end = end;
            }
            _ if is_arabic => pieces.push(at..end),
            _ => {}
        }
    }
    pieces
}

/// Whether Arabic words stay together across this sign.
fn joins(letter: char) -> bool {
    let separates = "|&;<>$=/\\\"'`~{}".contains(letter);
    let control = matches!(letter, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    script(letter) == Script::None && !separates && !control
}

/// The end of a part once its open brackets are closed, if they are.
fn close_brackets(text: &str, part: Range<usize>) -> Option<usize> {
    const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('«', '»')];
    let mut open = Vec::new();
    for letter in text[part.clone()].chars() {
        if let Some((_, close)) = PAIRS.iter().find(|(opening, _)| *opening == letter) {
            open.push(*close);
        } else if PAIRS.iter().any(|(_, close)| *close == letter) && open.pop() != Some(letter) {
            return None;
        }
    }
    let mut end = part.end;
    while let Some(close) = open.pop() {
        if !text[end..].starts_with(close) {
            return None;
        }
        end += close.len_utf8();
    }
    Some(end)
}

/// Adds the numbers and Arabic punctuation right after an Arabic part.
fn with_numbers(text: &str, mut end: usize) -> usize {
    loop {
        let rest = &text[end..];
        if let Some(sign) = rest.chars().next().filter(|c| matches!(c, '،' | '؛' | '؟')) {
            end += sign.len_utf8();
            continue;
        }
        let Some(after) = rest.strip_prefix(' ') else {
            return end;
        };
        let piece = after.split(char::is_whitespace).next().unwrap_or_default();
        match &words(piece)[..] {
            [word] if word.kind == WordKind::Number && word.range.start == 0 => {
                end += 1 + word.range.end;
            }
            _ => return end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text with its marks, spelled so that no editor reorders them.
    fn marked(text: &str) -> String {
        let mut out = String::new();
        let mut next = 0;
        for (at, mark) in isolates(text) {
            out += &text[next..at];
            out += match mark {
                ISOLATE => "{",
                END_OF_ISOLATE => "}",
                _ => "^",
            };
            next = at;
        }
        out + &text[next..]
    }

    fn parts(text: &str) -> Vec<&str> {
        islands(text, &[])
            .into_iter()
            .map(|island| &text[island])
            .collect()
    }

    #[test]
    fn a_command_with_a_quote_stays_whole() {
        assert_eq!(
            marked("شغّل git commit -m \"fix it\" الآن"),
            "شغّل {git commit -m \"fix it\"} الآن"
        );
        assert_eq!(marked("شغّل cat a.txt | wc ثم"), "شغّل {cat a.txt | wc} ثم");
    }

    #[test]
    fn a_number_belongs_to_an_option_or_to_the_arabic() {
        assert_eq!(marked("على --port 3000 الآن"), "على {--port 3000} الآن");
        assert_eq!(marked("شغّل a.ts 12 مرة"), "شغّل {a.ts} 12 مرة");
        assert_eq!(marked("بلغ ٣٠٪ و 12"), "بلغ ٣٠٪ و 12");
    }

    #[test]
    fn a_number_with_its_sign_belongs_to_the_name_before_it() {
        assert_eq!(marked("[Image #1] ما هذا؟"), "[{Image #1}] ما هذا؟");
        assert_eq!(marked("راجع PR #12 اليوم"), "راجع {PR #12} اليوم");
        assert_eq!(
            marked("بين [Image #1] و[Image #2]"),
            "بين [{Image #1}] و[{Image #2}]"
        );
        assert_eq!(marked("راجع وPR #12، ثم"), "راجع و{PR #12}، ثم");
        assert_eq!(marked("في وa.ts #3 هنا"), "في و{a.ts #3} هنا");
        assert_eq!(marked("المركز #1 في Docker 3"), "المركز {#1} في Docker 3");
    }

    #[test]
    fn an_arabic_letter_in_front_of_a_name_is_not_part_of_it() {
        assert_eq!(
            marked("عدّلت الملفين search.ts وREADME.md، ثم"),
            "عدّلت الملفين {search.ts} و{README.md}، ثم"
        );
        assert_eq!(marked("بين a.ts وb.ts وc.ts"), "بين {a.ts} و{b.ts} و{c.ts}");
        assert_eq!(marked("من a.md لsrc/b.rs"), "من {a.md} ل{src/b.rs}");
        assert_eq!(marked("مع -a و--force"), "مع {-a} و{--force}");
        assert_eq!(marked("في /tmp و~/ملف"), "في {/tmp} و{~/^ملف}");
        assert_eq!(marked("شغّل `a b` و`c d`."), "شغّل {`a b`} و{`c d`}.");
        assert_eq!(
            marked("كالـREADME.md وبالـa.md"),
            "كالـ{README.md} وبالـ{a.md}"
        );
        assert_eq!(marked("a.ts و/أو b.ts"), "{a.ts} و/أو {b.ts}");
        // The name may be Arabic, too. In a command it stays an argument.
        assert_eq!(
            marked("افتح وثيقة.md وملف.txt"),
            "افتح {وثيقة.md} {وملف.txt}"
        );
        assert_eq!(marked("شغّل cat وثيقة.md الآن"), "شغّل {cat وثيقة.md} الآن");
        assert_eq!(marked("شغّل mv ب.txt ملف.txt"), "شغّل {mv ب.txt ملف.txt}");
    }

    #[test]
    fn signs_at_the_end_of_a_language_stay_there() {
        assert_eq!(
            marked("بلغات Rust وC++ وC#، ثم C++."),
            "بلغات Rust و{C++} و{C#}، ثم {C++}."
        );
        assert_eq!(marked("بين C و F#"), "بين C و {F#}");
        assert_eq!(marked("النتيجة A+ و a + b"), "النتيجة {A+} و a + b");
    }

    #[test]
    fn brackets_are_never_torn() {
        assert_eq!(parts("[خطأ] فشل"), ["خطأ", "فشل"]);
        assert_eq!(parts("ok فشل (خطأ) هنا"), ["فشل (خطأ) هنا"]);
        assert_eq!(parts("ok فشل (خطأ)"), ["فشل (خطأ)"]);
        assert_eq!(parts("ok فشل (خطأ a)"), ["فشل", "خطأ"]);
    }

    #[test]
    fn a_name_keeps_its_ending_outside() {
        assert_eq!(parts("cat كيف-يعمل.md"), ["كيف-يعمل"]);
        assert_eq!(parts("cat ملف12.txt"), ["ملف12"]);
    }
}
