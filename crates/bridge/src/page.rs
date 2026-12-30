//! Makes a page of a reply. It comes from outside, so nothing in it acts:
//! HTML stays text, and pictures become links.

use arabic::isolate::isolates;
use arabic::letters::{Script, script};
use arabic::side::{Hint, Side, side};
use pulldown_cmark::{Alignment, Event, LinkType, Options, Parser, Tag, TagEnd};
use term::{addresses, has_hidden_controls, safe_copy};

use crate::ffi::{BlockData, BlockKind, CellData, CellPlace, PageData, RunData};

/// Longer replies than this don't exist. A file may still say so.
const LONGEST: usize = 400_000;
const MOST_BLOCKS: usize = 5_000;
/// Tables take long to lay out. What is beyond this is shown as it was written.
const MOST_CELLS: usize = 2_000;

const LEFT: char = '\u{2066}';
const RIGHT: char = '\u{2067}';
const END: char = '\u{2069}';

/// Reads Markdown.
pub(crate) fn page(markdown: &str) -> PageData {
    let shown = beginning(markdown);
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut builder = Builder::default();
    let mut cut = shown.len() < markdown.len();
    for (event, place) in Parser::new_ext(shown, options).into_offset_iter() {
        builder.take(event, &shown[place]);
        if builder.blocks.len() >= MOST_BLOCKS {
            cut = true;
            break;
        }
    }
    builder.end_paragraph();
    PageData {
        blocks: arrange(builder.blocks),
        cut,
    }
}

/// As much as is shown, up to the end of a line if there is one.
fn beginning(markdown: &str) -> &str {
    if markdown.len() <= LONGEST {
        return markdown;
    }
    let part = &markdown[..markdown.floor_char_boundary(LONGEST)];
    part.rfind('\n').map_or(part, |end| &part[..end])
}

/// A block that has no side yet.
struct Draft {
    block: BlockData,
    /// The outermost list it stands in, counted from 1, or 0.
    list: usize,
}

#[derive(Default)]
struct Table {
    places: Vec<CellPlace>,
    cells: Vec<CellData>,
}

/// Takes the events of a text one by one.
#[derive(Default)]
struct Builder {
    blocks: Vec<Draft>,
    /// The paragraph that is being read.
    runs: Vec<RunData>,
    strong: usize,
    slanted: usize,
    struck: usize,
    /// Links and pictures that are open. The outermost one counts.
    links: Vec<String>,
    /// How many runs there were when each picture began.
    pictures: Vec<usize>,
    /// The next number of each open list, if it has numbers.
    lists: Vec<Option<u64>>,
    /// How many outermost lists there were.
    count: usize,
    /// Of an item that has nothing yet.
    sign: Option<String>,
    quoted: usize,
    heading: u8,
    is_code: bool,
    table: Option<Table>,
    cells: usize,
}

impl Builder {
    fn take(&mut self, event: Event<'_>, source: &str) {
        match event {
            Event::Start(tag) => self.begin(tag),
            Event::End(tag) => self.end(tag, source),
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                self.say(&text, false);
            }
            Event::Code(text) => self.say(&text, true),
            Event::SoftBreak | Event::HardBreak => self.say("\n", false),
            Event::Rule => {
                self.end_paragraph();
                self.push(BlockKind::Rule, Vec::new());
            }
            Event::TaskListMarker(done) => {
                self.sign = Some(if done { "☑" } else { "☐" }.to_owned());
            }
            Event::InlineMath(text) | Event::DisplayMath(text) | Event::FootnoteReference(text) => {
                self.say(&text, false);
            }
        }
    }

    fn begin(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Strong => self.strong += 1,
            Tag::Emphasis => self.slanted += 1,
            Tag::Strikethrough => self.struck += 1,
            Tag::Link {
                link_type,
                dest_url,
                ..
            } => self.links.push(if link_type == LinkType::Email {
                format!("mailto:{dest_url}")
            } else {
                leads_to(&dest_url)
            }),
            Tag::Image { dest_url, .. } => {
                self.links.push(leads_to(&dest_url));
                self.pictures.push(self.runs.len());
            }
            Tag::TableHead | Tag::TableRow | Tag::TableCell => {}
            // Everything else begins a paragraph of its own.
            Tag::Heading { level, .. } => {
                self.end_paragraph();
                self.heading = level as u8;
            }
            Tag::BlockQuote(_) => {
                self.end_item_line();
                self.quoted += 1;
            }
            Tag::CodeBlock(_) => {
                self.end_item_line();
                self.is_code = true;
            }
            Tag::List(number) => {
                self.end_item_line();
                if self.lists.is_empty() {
                    self.count += 1;
                }
                self.lists.push(number);
            }
            Tag::Item => {
                self.end_paragraph();
                self.sign = Some(match self.lists.last_mut() {
                    Some(Some(number)) => {
                        let sign = format!("{number}.");
                        *number = number.saturating_add(1);
                        sign
                    }
                    _ => "•".to_owned(),
                });
            }
            Tag::Table(places) => {
                self.end_item_line();
                self.table = Some(Table {
                    places: places.into_iter().map(place_of).collect(),
                    cells: Vec::new(),
                });
            }
            _ => self.end_paragraph(),
        }
    }

    fn end(&mut self, tag: TagEnd, source: &str) {
        match tag {
            TagEnd::Strong => self.strong -= 1,
            TagEnd::Emphasis => self.slanted -= 1,
            TagEnd::Strikethrough => self.struck -= 1,
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => {
                if self.pictures.pop() == Some(self.runs.len()) {
                    // Without words, its address has to do.
                    let address = self.links.last().cloned().unwrap_or_default();
                    self.say(&address, false);
                }
                self.links.pop();
            }
            TagEnd::BlockQuote(_) => {
                self.end_paragraph();
                self.quoted -= 1;
            }
            TagEnd::CodeBlock => {
                self.is_code = false;
                let mut runs = std::mem::take(&mut self.runs);
                if let Some(last) = runs.last_mut() {
                    last.text.truncate(last.text.trim_end_matches('\n').len());
                }
                self.push(BlockKind::Code, runs);
            }
            TagEnd::List(_) => {
                self.end_item_line();
                self.lists.pop();
            }
            TagEnd::Item => self.end_item_line(),
            TagEnd::TableCell => {
                let runs = std::mem::take(&mut self.runs);
                if let Some(table) = &mut self.table {
                    let column = table.cells.len() % table.places.len().max(1);
                    let place = table.places.get(column).copied();
                    table.cells.push(CellData {
                        runs,
                        place: place.unwrap_or(CellPlace::Start),
                    });
                }
            }
            TagEnd::TableHead | TagEnd::TableRow => {}
            TagEnd::Table => self.end_table(source),
            _ => self.end_paragraph(),
        }
    }

    fn end_table(&mut self, source: &str) {
        let Some(table) = self.table.take() else {
            return;
        };
        self.cells += table.cells.len();
        if self.cells > MOST_CELLS {
            let text = safe_copy(source.trim_end());
            let runs = vec![RunData {
                text,
                code: true,
                ..RunData::default()
            }];
            return self.push(BlockKind::Code, runs);
        }
        self.push(BlockKind::Table, Vec::new());
        if let Some(draft) = self.blocks.last_mut() {
            draft.block.columns = u32::try_from(table.places.len()).unwrap_or(1);
            draft.block.cells = table.cells;
        }
    }

    /// Adds words to the paragraph.
    fn say(&mut self, text: &str, code: bool) {
        let code = code || self.is_code;
        // In code they may matter, so they are shown. In a text they do nothing
        // but turn it around.
        let text = if code {
            safe_copy(text)
        } else {
            text.chars().filter(|c| !is_hidden(*c)).collect()
        };
        let text: String = text
            .chars()
            .filter(|letter| !letter.is_control() || matches!(letter, '\n' | '\t'))
            .collect();
        let run = RunData {
            text,
            strong: self.strong > 0,
            slanted: self.slanted > 0,
            struck: self.struck > 0,
            code,
            link: self.links.first().cloned().unwrap_or_default(),
        };
        if run.text.is_empty() {
            return;
        }
        match self.runs.last_mut().filter(|last| is_alike(last, &run)) {
            Some(last) => last.text.push_str(&run.text),
            None => self.runs.push(run),
        }
    }

    fn end_paragraph(&mut self) {
        let mut runs = std::mem::take(&mut self.runs);
        // The rest of a line of HTML.
        if let Some(last) = runs.last_mut() {
            last.text.truncate(last.text.trim_end().len());
        }
        let kind = match self.heading {
            0 => BlockKind::Text,
            _ => BlockKind::Heading,
        };
        if !runs.is_empty() {
            self.push(kind, runs);
        }
        self.heading = 0;
    }

    /// The same where an item must show its sign, even if it says nothing.
    fn end_item_line(&mut self) {
        self.end_paragraph();
        if self.sign.is_some() {
            self.push(BlockKind::Text, Vec::new());
        }
    }

    fn push(&mut self, kind: BlockKind, runs: Vec<RunData>) {
        let small = |count: usize| u8::try_from(count).unwrap_or(u8::MAX);
        self.blocks.push(Draft {
            block: BlockData {
                kind,
                right: false,
                level: self.heading,
                depth: small(self.lists.len()),
                sign: self.sign.take().unwrap_or_default(),
                quoted: small(self.quoted),
                runs,
                columns: 0,
                cells: Vec::new(),
            },
            list: if self.lists.is_empty() { 0 } else { self.count },
        });
    }
}

fn is_alike(one: &RunData, other: &RunData) -> bool {
    let look = |run: &RunData| (run.strong, run.slanted, run.struck, run.code);
    look(one) == look(other) && one.link == other.link
}

fn is_hidden(letter: char) -> bool {
    has_hidden_controls(letter.encode_utf8(&mut [0; 4]))
}

fn place_of(alignment: Alignment) -> CellPlace {
    match alignment {
        Alignment::None | Alignment::Left => CellPlace::Start,
        Alignment::Center => CellPlace::Middle,
        Alignment::Right => CellPlace::End,
    }
}

/// An address that may be opened after a look at it, or nothing.
fn leads_to(address: &str) -> String {
    let scheme = (address.split_once(':'))
        .filter(|(scheme, _)| !scheme.contains(['/', '?', '#']))
        // As in `main.rs:42`.
        .filter(|(_, rest)| !rest.starts_with(|c: char| c.is_ascii_digit()))
        // As in `C:\a.rs`.
        .filter(|(scheme, _)| !cfg!(windows) || scheme.len() > 1);
    let known = scheme.is_none_or(|(scheme, _)| {
        ["http", "https", "mailto", "file"]
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known))
    });
    if known && !address.starts_with('#') && !address.contains(|c: char| c.is_control()) {
        address.to_owned()
    } else {
        String::new()
    }
}

/// Gives everything its side.
fn arrange(drafts: Vec<Draft>) -> Vec<BlockData> {
    let mut all = String::new();
    let mut lists: Vec<String> = Vec::new();
    for draft in &drafts {
        let mut text = prose(&draft.block.runs);
        for cell in &draft.block.cells {
            text.push(' ');
            text.push_str(&prose(&cell.runs));
        }
        if draft.block.kind == BlockKind::Code {
            continue;
        }
        if draft.list > 0 {
            lists.resize(lists.len().max(draft.list), String::new());
            lists[draft.list - 1].push_str(&text);
            lists[draft.list - 1].push(' ');
        }
        all.push_str(&text);
        all.push(' ');
    }
    let whole = side_of(&all);
    let lists: Vec<Side> = lists.iter().map(|text| side_of(text)).collect();
    let arranged = drafts.into_iter().map(|draft| {
        let mut block = draft.block;
        let list = draft.list.checked_sub(1).and_then(|list| lists.get(list));
        let outer = match block.kind {
            BlockKind::Code => return block,
            BlockKind::Table => {
                let texts: Vec<_> = block.cells.iter().map(|cell| prose(&cell.runs)).collect();
                let outer = side_of(&texts.join(" "));
                for cell in &mut block.cells {
                    let own = side_of(&prose(&cell.runs));
                    cell.runs = settled(std::mem::take(&mut cell.runs), own, outer);
                }
                block.right = outer == Side::Right;
                return block;
            }
            BlockKind::Rule => whole,
            _ => {
                let text = prose(&block.runs);
                let own = side_of(&text);
                let around = match (list, block.kind) {
                    (Some(list), _) => *list,
                    // A name alone says nothing about its side.
                    (None, BlockKind::Heading) if !has_arabic(&text) => whole,
                    _ => Side::Left,
                };
                let outer = if own == Side::Right { own } else { around };
                block.runs = settled(std::mem::take(&mut block.runs), own, outer);
                outer
            }
        };
        block.right = outer == Side::Right;
        block
    });
    arranged.collect()
}

/// The words that decide on a side. Code counts for nothing.
fn prose(runs: &[RunData]) -> String {
    let mut text = String::new();
    for run in runs {
        if run.code {
            text.push_str("`x`");
        } else {
            text.push_str(&run.text);
        }
    }
    text
}

fn side_of(text: &str) -> Side {
    let hint = Hint {
        prose: true,
        ..Hint::default()
    };
    side(text, hint)
}

fn has_arabic(text: &str) -> bool {
    text.contains(|letter| script(letter) == Script::Rtl)
}

/// Finds the addresses in a paragraph and sets the marks that keep its parts in
/// order. `own` is the side its words ask for, `outer` the one it stands on.
fn settled(runs: Vec<RunData>, own: Side, outer: Side) -> Vec<RunData> {
    let mut runs: Vec<_> = runs.into_iter().flat_map(with_links).collect();
    let mixed = own == Side::Right || runs.iter().any(|run| has_arabic(&run.text));
    if own == Side::Right {
        for words in runs.chunk_by_mut(|one, other| one.code == other.code) {
            if !words[0].code {
                mark(words);
            }
        }
    }
    if mixed {
        for run in runs.iter_mut().filter(|run| run.code) {
            run.text = format!("{LEFT}{}{END}", run.text);
        }
    }
    if own != outer {
        let begins = if own == Side::Right { RIGHT } else { LEFT };
        if let Some(first) = runs.first_mut() {
            first.text.insert(0, begins);
        }
        if let Some(last) = runs.last_mut() {
            last.text.push(END);
        }
    }
    runs
}

/// Sets the marks for code and numbers in Arabic words.
fn mark(runs: &mut [RunData]) {
    let text: String = runs.iter().map(|run| run.text.as_str()).collect();
    let marks = isolates(&text);
    let mut marks = marks.into_iter().peekable();
    let mut begin = 0;
    let count = runs.len();
    for (index, run) in runs.iter_mut().enumerate() {
        let end = begin + run.text.len();
        let mut marked = String::with_capacity(run.text.len());
        let mut done = begin;
        while let Some((at, sign)) =
            marks.next_if(|(at, _)| *at < end || (index + 1 == count && *at == end))
        {
            marked.push_str(&text[done..at]);
            marked.push(sign);
            done = at;
        }
        marked.push_str(&text[done..end]);
        run.text = marked;
        begin = end;
    }
}

/// Cuts a run where an address stands in it.
fn with_links(run: RunData) -> Vec<RunData> {
    if run.code || !run.link.is_empty() {
        return vec![run];
    }
    let mut parts = Vec::new();
    let mut done = 0;
    let mut add = |range: std::ops::Range<usize>, link: &str| {
        if !range.is_empty() {
            parts.push(RunData {
                text: run.text[range].to_owned(),
                link: link.to_owned(),
                ..run.clone()
            });
        }
    };
    for place in addresses(&run.text) {
        add(done..place.start, "");
        add(place.clone(), &run.text[place.clone()]);
        done = place.end;
    }
    add(done..run.text.len(), "");
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::{BlockData, BlockKind, CellPlace, RunData};

    fn blocks(markdown: &str) -> Vec<BlockData> {
        let page = page(markdown);
        assert!(!page.cut);
        page.blocks
    }

    fn only(markdown: &str) -> BlockData {
        let mut blocks = blocks(markdown);
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        blocks.remove(0)
    }

    fn is_mark(letter: &char) -> bool {
        matches!(letter, '\u{2066}'..='\u{2069}' | '\u{200E}')
    }

    /// The words, without the marks that keep them in order.
    fn words(runs: &[RunData]) -> String {
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        text.chars().filter(|letter| !is_mark(letter)).collect()
    }

    fn plain(text: &str) -> RunData {
        RunData {
            text: text.to_owned(),
            ..RunData::default()
        }
    }

    #[test]
    fn a_reply_becomes_paragraphs() {
        let blocks = blocks(
            "## A plan\n\nOne *two* **three** ~~four~~ `five`.\n\n---\n\n```rust\nfn main() {\n\tx\n}\n```\n",
        );
        let kinds: Vec<_> = blocks.iter().map(|block| block.kind).collect();
        let all = [
            BlockKind::Heading,
            BlockKind::Text,
            BlockKind::Rule,
            BlockKind::Code,
        ];
        assert_eq!(kinds, all);
        assert_eq!(blocks[0].level, 2);
        let slanted = RunData {
            slanted: true,
            ..plain("two")
        };
        let strong = RunData {
            strong: true,
            ..plain("three")
        };
        let struck = RunData {
            struck: true,
            ..plain("four")
        };
        let code = RunData {
            code: true,
            ..plain("five")
        };
        let runs = [
            plain("One "),
            slanted,
            plain(" "),
            strong,
            plain(" "),
            struck,
            plain(" "),
            code,
            plain("."),
        ];
        assert_eq!(blocks[1].runs, runs);
        assert_eq!(words(&blocks[3].runs), "fn main() {\n\tx\n}");
    }

    #[test]
    fn a_new_line_stays_one() {
        assert_eq!(words(&only("one\ntwo  \nthree").runs), "one\ntwo\nthree");
    }

    #[test]
    fn items_have_their_sign_and_depth() {
        let blocks = blocks(
            "3. first\n\n   more of it\n4. second\n   - inner\n\n     ```\n     code\n     ```\n5.\n6. - both\n\n- [x] done\n- [ ] open\n",
        );
        let all: Vec<_> = (blocks.iter())
            .map(|block| (block.sign.as_str(), block.depth, words(&block.runs)))
            .collect();
        let expected = [
            ("3.", 1, "first"),
            ("", 1, "more of it"),
            ("4.", 1, "second"),
            ("•", 2, "inner"),
            ("", 2, "code"),
            ("5.", 1, ""),
            ("6.", 1, ""),
            ("•", 2, "both"),
            ("☑", 1, "done"),
            ("☐", 1, "open"),
        ];
        let expected = expected.map(|(sign, depth, words)| (sign, depth, words.to_owned()));
        assert_eq!(all, expected);
    }

    #[test]
    fn a_quote_holds_anything() {
        let blocks = blocks("> one\n>\n> - two\n>\n> > three\n\nfour");
        let all: Vec<_> = (blocks.iter())
            .map(|block| (block.quoted, block.depth, words(&block.runs)))
            .collect();
        let expected = [
            (1, 0, "one"),
            (1, 1, "two"),
            (2, 0, "three"),
            (0, 0, "four"),
        ];
        assert_eq!(all, expected.map(|(q, d, words)| (q, d, words.to_owned())));
    }

    #[test]
    fn html_stays_text() {
        let shown: String = (blocks("<script>alert(1)</script>\n\na <b onclick=x>b</b> &amp; c"))
            .iter()
            .map(|block| words(&block.runs) + "|")
            .collect();
        assert_eq!(shown, "<script>alert(1)</script>|a <b onclick=x>b</b> & c|");
    }

    #[test]
    fn pictures_become_their_words() {
        let block = only("see ![a **map**](https://a.b/x.png) and ![](https://a.b/y.png)");
        let links: Vec<_> = (block.runs.iter())
            .map(|run| (run.text.as_str(), run.link.as_str()))
            .filter(|(_, link)| !link.is_empty())
            .collect();
        let expected = [
            ("a ", "https://a.b/x.png"),
            ("map", "https://a.b/x.png"),
            ("https://a.b/y.png", "https://a.b/y.png"),
        ];
        assert_eq!(links, expected);
    }

    #[test]
    fn addresses_are_links_and_what_could_act_is_not() {
        let links = |markdown: &str| -> Vec<(String, String)> {
            let block = only(markdown);
            (block.runs.into_iter())
                .filter(|run| !run.link.is_empty())
                .map(|run| (run.text, run.link))
                .collect()
        };
        let link = |text: &str, link: &str| (text.to_owned(), link.to_owned());
        assert_eq!(
            links("see [it](https://a.b/c) or (https://a.b/d_e?f=1&g)."),
            [
                link("it", "https://a.b/c"),
                link("https://a.b/d_e?f=1&g", "https://a.b/d_e?f=1&g")
            ]
        );
        assert_eq!(
            links("[a](src/a.rs#L4) <me@a.b> [b](<file:///tmp/a b>)"),
            [
                link("a", "src/a.rs#L4"),
                link("me@a.b", "mailto:me@a.b"),
                link("b", "file:///tmp/a b")
            ]
        );
        assert_eq!(links("`https://a.b/c`"), []);
        for bad in [
            "javascript:alert(1)",
            "vscode://a/b",
            "data:text/html,x",
            "JAVASCRIPT:x",
            "",
        ] {
            assert_eq!(links(&format!("[a](<{bad}>)")), [], "{bad}");
        }
    }

    #[test]
    fn every_paragraph_has_its_side() {
        let blocks = blocks(
            "# Harbor\n\nأصلحت الملف وشغّلت الاختبارات.\n\nQt تعرض النص صحيحًا هنا.\n\nAll tests pass now.\n\n2026-12-29 أصلحنا الخادم وعاد إلى العمل.\n\n```\nمرحبا يا عالم\n```",
        );
        let sides: Vec<_> = blocks.iter().map(|block| block.right).collect();
        // The heading belongs to an Arabic page.
        assert_eq!(sides, [true, true, true, false, true, false]);
        assert!(!only("# Harbor").right);
    }

    #[test]
    fn a_list_stands_on_one_side() {
        let blocks = blocks("- أصلحت الملف الأول\n- run `npm test`.\n- أصلحت الملف الثاني");
        assert!(blocks.iter().all(|block| block.right));
        // Its full stop stays at its end.
        let text: String = blocks[1].runs.iter().map(|run| run.text.as_str()).collect();
        assert!(text.starts_with('\u{2066}') && text.ends_with(".\u{2069}"));
    }

    #[test]
    fn code_in_an_arabic_paragraph_keeps_its_order() {
        let block = only("شغّل `npm run build -- --verbose` ثم افتح src/a.ts:42 الآن");
        let code = block.runs.iter().find(|run| run.code).expect("code");
        assert_eq!(code.text, "\u{2066}npm run build -- --verbose\u{2069}");
        let last = block.runs.last().expect("a run");
        assert!(
            last.text.contains("\u{2066}src/a.ts:42\u{2069}"),
            "{last:?}"
        );
        // An English one needs none of it.
        let english = only("Run `npm test` in src/a.ts now");
        assert!(
            !english
                .runs
                .iter()
                .any(|run| run.text.contains(|c| is_mark(&c)))
        );
    }

    #[test]
    fn hidden_signs_go_or_are_written_out() {
        let block = only("a\u{202E}b\u{7} `x\u{202E}y`");
        let text: String = block.runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(text, "ab x<U+202E>y");
        let code = only("```\nx\u{202E}y\n```");
        assert_eq!(code.runs[0].text, "x<U+202E>y");
    }

    #[test]
    fn a_table_has_rows_and_places() {
        let table = only("| name | الحال | n |\n|:-:|---|--:|\n| a | `b` | 3 |\n| c |\n");
        assert_eq!((table.kind, table.columns), (BlockKind::Table, 3));
        let cells: Vec<_> = table.cells.iter().map(|cell| words(&cell.runs)).collect();
        assert_eq!(cells, ["name", "الحال", "n", "a", "b", "3", "c", "", ""]);
        let places: Vec<_> = table.cells[..3].iter().map(|cell| cell.place).collect();
        assert_eq!(
            places,
            [CellPlace::Middle, CellPlace::Start, CellPlace::End]
        );
        assert!(!table.right);
        let arabic = only("| الملف | الحال |\n|---|---|\n| a.ts. | تم إصلاحه |\n");
        assert!(arabic.right);
        assert_eq!(arabic.cells[2].runs[0].text, "\u{2066}a.ts.\u{2069}");
    }

    #[test]
    fn a_giant_reply_stays_small() {
        let row = "| a | b |\n";
        let table = format!("| a | b |\n|---|---|\n{}", row.repeat(9_000));
        let shown = only(&table);
        assert_eq!(shown.kind, BlockKind::Code);
        assert!(words(&shown.runs).starts_with("| a | b |\n|---|"));

        let long = "كلمة\n\n".repeat(200_000);
        let long = page(&long);
        assert!(long.cut && !long.blocks.is_empty() && long.blocks.len() <= 5_000);
        let line = page(&"ب".repeat(1_000_000));
        assert!(line.cut && line.blocks.len() == 1);
        // This must not take forever, nor all the memory.
        page(&">".repeat(300_000));
        page(&"- ".repeat(150_000));
        page(&"[".repeat(300_000));
    }

    #[test]
    fn an_unfinished_reply_is_shown_too() {
        let blocks = blocks("أكتب الآن:\n\n```sh\nnpm te");
        assert_eq!(words(&blocks[1].runs), "npm te");
        assert!(page("").blocks.is_empty());
    }
}
