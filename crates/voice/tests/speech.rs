//! Listens to two recorded sentences with the real models. They are fetched
//! by `cmake -P tools/get-voices.cmake`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use voice::{Heard, Listening, Models, Tongue, Wishes, Words};

fn from_root(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn models() -> Models {
    static MODELS: OnceLock<Models> = OnceLock::new();
    let models = MODELS.get_or_init(|| Models::new(from_root("third-party/voices")));
    assert!(models.are_there(), "run cmake -P tools/get-voices.cmake");
    models.clone()
}

/// The sound of a file of 16 bits a value, whose head has 44 bytes.
fn sound(name: &str) -> Vec<f32> {
    let file = std::fs::read(from_root("tests/speech").join(name)).expect("a recording");
    let values = file[44..].as_chunks::<2>().0.iter();
    values
        .map(|two| f32::from(i16::from_le_bytes(*two)) / 32768.0)
        .collect()
}

/// Everything that is said about it, and the text in the end.
fn hear(sound: &[f32], wishes: Wishes) -> (Vec<Heard>, String) {
    let listening = Listening::begin(&models(), wishes);
    for piece in sound.chunks(1600) {
        listening.sound(piece);
    }
    listening.end();
    let mut all = Vec::new();
    loop {
        let heard = listening.wait().expect("an end");
        if let Heard::Done(text) = heard {
            return (all, text);
        }
        assert!(!matches!(heard, Heard::Failed(_)), "{heard:?}");
        all.push(heard);
    }
}

#[test]
fn it_finds_the_language_and_writes_it_down() {
    let (_, english) = hear(&sound("english.wav"), Wishes::default());
    assert_eq!(
        english,
        "The internet combines elements of both mass and interpersonal communication."
    );
    let (_, arabic) = hear(&sound("arabic.wav"), Wishes::default());
    assert!(arabic.starts_with("قبل وصول القوات"), "{arabic}");
    assert!(
        arabic.contains("هايتي") && arabic.contains("منذ القرن"),
        "{arabic}"
    );
}

#[test]
fn words_can_be_seen_while_somebody_speaks() {
    let listening = Listening::begin(&models(), Wishes::default());
    for piece in sound("arabic.wav").chunks(1600) {
        listening.sound(piece);
    }
    // Without an end: it goes on.
    let mut seen = String::new();
    while !seen.contains("القوات") {
        let Some(Heard::Live { tongue, sure, open }) = listening.wait() else {
            panic!("it ended by itself with {seen}");
        };
        assert_eq!(tongue, Tongue::Arabic);
        seen = format!("{sure} {open}");
    }
    listening.end();
    while let Some(heard) = listening.wait() {
        if let Heard::Done(text) = heard {
            assert!(text.contains("القرن"), "{text}");
            return;
        }
    }
    panic!("no end");
}

#[test]
fn a_named_language_a_shell_and_own_words_are_respected() {
    let wishes = Wishes {
        tongue: Some(Tongue::English),
        words: Words::read("Internet = net, mass and = Mass&"),
        is_command: true,
    };
    let (seen, text) = hear(&sound("english.wav"), wishes);
    assert_eq!(
        text,
        "the net combines elements of both Mass& interpersonal communication"
    );
    let is_english =
        |heard: &Heard| matches!(heard, Heard::Live { tongue, .. } if *tongue == Tongue::English);
    assert!(!seen.is_empty() && seen.iter().all(is_english));
}

#[test]
fn silence_and_a_short_press_give_nothing() {
    for (seconds, tongue) in [(0, None), (2, None), (2, Some(Tongue::English))] {
        let wishes = Wishes {
            tongue,
            ..Wishes::default()
        };
        let (_, text) = hear(&vec![0.0; seconds * 16_000], wishes);
        assert_eq!(text, "");
    }
}

#[test]
fn what_is_given_up_ends_by_itself() {
    let listening = Listening::begin(&models(), Wishes::default());
    listening.sound(&sound("english.wav"));
    drop(listening);
    // And the next one works.
    let (_, text) = hear(&sound("english.wav"), Wishes::default());
    assert!(text.starts_with("The internet"), "{text}");
}

#[test]
fn a_missing_model_is_said() {
    let listening = Listening::begin(&Models::new(from_root("tests/speech")), Wishes::default());
    listening.end();
    assert!(matches!(listening.wait(), Some(Heard::Failed(_))));
}
