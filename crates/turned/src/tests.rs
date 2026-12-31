use grid::Look;

use super::*;

fn row(text: &str, cols: usize) -> Arc<Line> {
    let mut line = Line {
        looks: vec![Look::default()],
        ..Line::default()
    };
    let blank = Unit {
        text: " ",
        cell: 0,
        width: 1,
    };
    let units = letters(text)
        .into_iter()
        .chain(std::iter::repeat(blank))
        .take(cols);
    for unit in units {
        let at = u32::try_from(line.text.len()).expect("short");
        line.text.push_str(unit.text);
        line.cells.push(Cell {
            at,
            width: 1,
            ..Cell::default()
        });
    }
    Arc::new(line)
}

/// What Claude Code makes of a text on Windows.
fn as_sent(text: &str) -> String {
    let units = letters(text);
    let texts: Vec<&str> = units.iter().map(|unit| unit.text).collect();
    turn(&texts, None).iter().map(|at| texts[*at]).collect()
}

fn read(rows: &[&str], cursor: Option<(usize, usize)>, believed: bool) -> Vec<String> {
    let lines: Vec<_> = rows.iter().map(|text| row(text, 130)).collect();
    let turned = back(
        &lines,
        cursor,
        believed.then_some(0),
        &mut Memory::default(),
    );
    (lines.iter().zip(turned))
        .map(|(line, turned)| turned.map_or_else(|| Arc::clone(line), |turned| turned.line))
        .map(|line| line.text.trim_end().to_owned())
        .collect()
}

const SENTENCES: &[&str] = &[
    "هذا اختبار اللغة العربية",
    "وصلت رسالتك، والعربية تعمل جيدًا. أقرأ ما تكتبه وأردّ عليك بالعربية بلا مشكلة.",
    "ما تزال الصورة التي أرسلتها في البداية بانتظار تعليماتك: أخبرني ماذا تريد أن أفعل بها، أو اطلب أي شيء آخر في",
    "مشروع Seaglass.",
    "العربية على Windows مع npm 24، (مثال).",
    "حذفت 12 ملفًا من المجلد src/app في 3.5 ثوانٍ.",
    "عند الساعة 12:30 يبدأ العمل، وينتهي في 14:00.",
    "النسخة 0.2.2 صدرت يوم 30-12-2026 مع 1,250 تغييرًا.",
    "شغّل الأمر git commit -m \"fix\" ثم git push في المجلد نفسه.",
    "- إصلاح الفراغات في الأوامر (الخطوة الأولى)",
    "1. افتح الإعدادات ثم اختر اللغة العربية",
    "هل الملف README.md موجود؟ نعم!",
    "Fix the ملف in README now",
    "Seaglass طرفية تعرض العربية كما تُقرأ، وفيها جلسات كثيرة ومشاريع.",
    "The word مرحبا means hello, and عالم means world.",
    "تعمل على Windows و Linux معًا من دون إعداد 100%.",
];

#[test]
fn every_text_comes_back_as_it_was() {
    for text in SENTENCES {
        assert_ne!(as_sent(text), *text);
        assert_eq!(text_back(&as_sent(text), true), *text);
        for before in ["", "● ", "  ", "❯ "] {
            let sent = format!("{before}{}", as_sent(text));
            assert_eq!(read(&[&sent], None, true), [format!("{before}{text}")]);
        }
    }
}

#[test]
fn what_claude_code_writes_on_windows_is_read() {
    // Recorded from version 2.1.358.
    let shown = read(&["❯\u{a0} ةيبرعلا ةغللا رابتخا اذه"], Some((0, 26)), true);
    assert_eq!(shown, ["❯\u{a0}هذا اختبار اللغة العربية"]);
    let shown = read(
        &["❯\u{a0} .)لاثم( ،npm 24 عم Windows ىلع ةيبرعلا ةغللا رابتخا اذه"],
        Some((0, 57)),
        true,
    );
    assert_eq!(
        shown,
        ["❯\u{a0}هذا اختبار اللغة العربية على Windows مع npm 24، (مثال)."]
    );
    // With the cursor inside, nothing is pushed on.
    let shown = read(&["❯\u{a0}ةيبرعلا ةغللا رابتخا اذه"], Some((0, 23)), true);
    assert_eq!(shown, ["❯\u{a0}هذا اختبار اللغة العربية"]);
    let shown = read(&["❯\u{a0}Fix فلم README نآلا"], Some((0, 21)), true);
    assert_eq!(shown, ["❯\u{a0}Fix ملف README الآن"]);
}

#[test]
fn every_cell_knows_where_it_was() {
    let sent = format!("● {}", as_sent("مرحبا npm"));
    let turned = back(&[row(&sent, 14)], None, Some(0), &mut Memory::default())
        .remove(0)
        .expect("it was turned");
    assert_eq!(turned.line.text, "● مرحبا npm   ");
    assert_eq!(turned.from, [0, 1, 10, 9, 8, 7, 6, 5, 2, 3, 4, 11, 12, 13]);
    let cells = 0..turned.line.cells.len();
    let letters: Vec<_> = cells.map(|cell| turned.line.text_of(cell)).collect();
    assert_eq!(letters.concat(), turned.line.text);
}

#[test]
fn text_in_order_is_left_alone() {
    // Another program, or a Claude Code that does it no more.
    for text in SENTENCES.iter().filter(|text| text.contains(" ال")) {
        assert_eq!(read(&[text], None, true), [*text]);
    }
    for text in SENTENCES {
        assert_eq!(read(&[text], None, false), [*text]);
    }
    let latin = ["$ ls -la", "a table │ of words", ""];
    assert_eq!(read(&latin, Some((0, 3)), true), latin);
}

#[test]
fn what_was_turned_is_known_by_its_words() {
    // It stays on the screen after the program has gone.
    let sent = as_sent("وصلت رسالتك، والعربية تعمل جيدًا مع اللغة");
    assert_eq!(
        read(&[&sent], None, false),
        ["وصلت رسالتك، والعربية تعمل جيدًا مع اللغة"]
    );
}

#[test]
fn texts_beside_each_other_are_turned_on_their_own() {
    let sent = format!(
        "│ {} │ {} │     {}",
        as_sent("الاسم الأول"),
        as_sent("ملف src"),
        as_sent("يسار")
    );
    assert_eq!(
        read(&[&sent], None, true),
        ["│ الاسم الأول │ ملف src │     يسار"]
    );
}

#[test]
fn a_row_that_goes_on_begins_with_what_had_no_room() {
    // `Seaglass جديد` and `جديد Seaglass` look the same once turned.
    let above = as_sent("هذا مشروع كبير جدا وفيه برنامج");
    let below = "Seaglass ديدج";
    let long = "x".repeat(36);
    let rows = [&*long, &*above, below];
    // Here there was room for the short word, so the long one came first.
    assert_eq!(read(&rows, None, true)[2], "Seaglass جديد");
    let long = "x".repeat(60);
    assert_eq!(
        read(&[&long, &above, below], None, true)[2],
        "جديد Seaglass"
    );
}

#[test]
fn what_the_cursor_told_is_remembered() {
    let mut memory = Memory::default();
    let mut shown = |sent: &str, cursor| {
        let turned = back(&[row(sent, 60)], cursor, Some(0), &mut memory).remove(0);
        turned
            .expect("it was turned")
            .line
            .text
            .trim_end()
            .to_owned()
    };
    let sent = "Claude نيفلملا حلصأ";
    assert_eq!(shown(&format!("● {sent}"), None), "● أصلح الملفين Claude");
    // The cursor stands behind it, so it began on the left.
    let typed = format!("❯\u{a0}{sent}");
    let typed = shown(&typed, Some((0, 21)));
    assert_eq!(typed, "❯\u{a0}Claude أصلح الملفين");
    assert_eq!(shown(&format!("❯ {sent}"), None), "❯ Claude أصلح الملفين");
}
