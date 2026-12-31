//! Words that are known to be heard wrong, and those of the person.

/// Heard so again and again, and hardly ever meant. An English "p" often comes
/// as a "b", and English words in Arabic speech come in Arabic letters.
const KNOWN: &[(&str, &str)] = &[
    ("bull request", "pull request"),
    ("bull requests", "pull requests"),
    ("red me", "README"),
    ("read me file", "README file"),
    ("the read me", "the README"),
    ("type script", "TypeScript"),
    ("java script", "JavaScript"),
    ("git hub", "GitHub"),
    ("local host", "localhost"),
    ("jason file", "JSON file"),
    ("clod code", "Claude Code"),
    ("cloud code", "Claude Code"),
    ("laude code", "Claude Code"),
    ("laude", "Claude"),
    ("sea glass", "Seaglass"),
    ("npm", "npm"),
    ("npm installed", "npm install"),
    ("جيتهاب", "GitHub"),
    ("جيت هاب", "GitHub"),
    ("غيت هاب", "GitHub"),
    ("جت هاب", "GitHub"),
    ("بول ريكويست", "pull request"),
    ("رسالة كوميت", "رسالة commit"),
    ("رسالة كوفيد", "رسالة commit"),
    ("كلود كود", "Claude Code"),
    ("تايب سكريبت", "TypeScript"),
    ("جافا سكريبت", "JavaScript"),
    ("ان بي ام", "npm"),
    ("mbm install", "npm install"),
];

/// The most that are read of what the person wrote.
const MOST_WORDS: usize = 200;

/// What the person wants to have written: words to expect, and words to
/// replace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    expected: Vec<String>,
    fixes: Vec<(Vec<String>, String)>,
}

/// What a terminal hears often. A stronger wish would make it invent them.
const EXPECTED: &str = "npm install, git commit, git push, README, Claude, Seaglass, sudo, \
    localhost, pull request, JSON, TypeScript, JavaScript, Python, Rust, Docker, GitHub, SSH, \
    API, branch, merge, deploy, terminal, server, port";

impl Words {
    /// Reads them as they stand in the settings: "Seaglass, bull = pull".
    #[must_use]
    pub fn read(text: &str) -> Self {
        let mut words = Self::default();
        for one in text.split([',', '،']).take(MOST_WORDS) {
            let (heard, written) = one.split_once('=').unwrap_or(("", one));
            let (heard, written) = (parts(heard), written.trim());
            if written.is_empty() {
                continue;
            }
            words.expected.push(written.to_owned());
            if !heard.is_empty() {
                words.fixes.push((heard, written.to_owned()));
            }
        }
        words
    }

    /// One text with everything that may be said.
    pub(crate) fn hint(&self) -> String {
        let mut all = self.expected.join(", ");
        if !all.is_empty() {
            all.push_str(", ");
        }
        all + EXPECTED
    }

    /// The text with the wrong words replaced. The person's own come first, and
    /// longer ones before shorter ones.
    #[must_use]
    pub fn fixed(&self, text: &str) -> String {
        let words: Vec<&str> = text.split_whitespace().collect();
        let plain: Vec<String> = words.iter().map(|word| plain(word)).collect();
        let mut whole: Vec<String> = Vec::with_capacity(words.len());
        let mut at = 0;
        while at < words.len() {
            let left = &plain[at..];
            let own = self
                .fixes
                .iter()
                .map(|(heard, written)| (heard.clone(), written.as_str()));
            let own = longest(own, left);
            let found = own.or_else(|| {
                let known = KNOWN
                    .iter()
                    .map(|(heard, written)| (parts(heard), *written));
                longest(known, left)
            });
            if let Some((count, written)) = found {
                let (first, last) = (words[at], words[at + count - 1]);
                whole.push(format!(
                    "{}{written}{}",
                    signs_before(first),
                    signs_after(last)
                ));
                at += count;
            } else if is_port(&plain, at) {
                whole.push(format!("{}port", signs_before(words[at])));
                at += 1;
            } else {
                whole.push(words[at].to_owned());
                at += 1;
            }
        }
        whole.join(" ")
    }
}

/// The longest of these that the words begin with, and how many words it has.
fn longest<'a>(
    fixes: impl Iterator<Item = (Vec<String>, &'a str)>,
    words: &[String],
) -> Option<(usize, &'a str)> {
    fixes
        .filter(|(heard, _)| words.starts_with(heard))
        .map(|(heard, written)| (heard.len(), written))
        .max_by_key(|(count, _)| *count)
}

/// "board 3000" can only be a port.
fn is_port(words: &[String], at: usize) -> bool {
    let number = words.get(at + 1).map(|next| next.replace(',', ""));
    let number = number.and_then(|next| next.parse::<u16>().ok());
    words[at] == "board" && number.is_some_and(|number| number >= 80)
}

fn parts(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(plain)
        .filter(|word| !word.is_empty())
        .collect()
}

/// A word without the signs around it, and without what is often written in
/// two ways.
fn plain(word: &str) -> String {
    let word = word.trim_matches(is_sign).to_lowercase();
    let letters = word
        .chars()
        .filter(|letter| !matches!(letter, '\u{64b}'..='\u{652}' | '\u{640}'));
    let same = |letter| match letter {
        'أ' | 'إ' | 'آ' => 'ا',
        other => other,
    };
    letters.map(same).collect()
}

fn is_sign(letter: char) -> bool {
    !letter.is_alphanumeric()
}

fn signs_before(word: &str) -> &str {
    &word[..word.len() - word.trim_start_matches(is_sign).len()]
}

fn signs_after(word: &str) -> &str {
    &word[word.trim_end_matches(is_sign).len()..]
}

/// What was said to a shell. It is no sentence, so it has no full stop and no
/// capital at the start.
#[must_use]
pub fn as_command(text: &str) -> String {
    let text = text.trim_end_matches(['.', '،', ',']);
    let mut letters = text.chars();
    let Some(first) = letters.next() else {
        return String::new();
    };
    // README and API stay as they are.
    let is_name = letters.clone().next().is_some_and(char::is_uppercase);
    if is_name {
        return text.to_owned();
    }
    first.to_lowercase().chain(letters).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_often_heard_wrong_is_put_right() {
        let words = Words::default();
        for (heard, meant) in [
            (
                "Create a bull request and ask Laude.",
                "Create a pull request and ask Claude.",
            ),
            ("Open the red me and fix it.", "Open the README and fix it."),
            (
                "Start the server on board 3,000.",
                "Start the server on port 3,000.",
            ),
            ("Three people sit on board 3", "Three people sit on board 3"),
            ("Pran NPM installed, then go", "Pran npm install, then go"),
            (
                "ارفع التعديلات إلى جيتهاب، واكتب رسالة كوفيد قصيرة.",
                "ارفع التعديلات إلى GitHub، واكتب رسالة commit قصيرة.",
            ),
            ("شغل إن بي أم", "شغل npm"),
            ("They read me a story", "They read me a story"),
            ("", ""),
        ] {
            assert_eq!(words.fixed(heard), meant);
        }
    }

    #[test]
    fn the_words_of_the_person_come_first() {
        let words = Words::read("Itqan, red me = red ME , bull request now=later، = , x =");
        assert_eq!(words.expected, ["Itqan", "red ME", "later"]);
        assert_eq!(words.fixed("(Red me) bull request now!"), "(red ME) later!");
        assert_eq!(words.fixed("a bull request"), "a pull request");
        assert!(
            words
                .hint()
                .starts_with("Itqan, red ME, later, npm install")
        );
        assert_eq!(Words::read(""), Words::default());
    }

    #[test]
    fn a_shell_gets_no_sentence() {
        assert_eq!(as_command("Git status."), "git status");
        assert_eq!(as_command("README"), "README");
        assert_eq!(as_command("ls"), "ls");
        assert_eq!(as_command("."), "");
        assert_eq!(as_command("افتح الملف."), "افتح الملف");
    }
}
