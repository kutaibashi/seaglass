//! The 64 cases that were written down before the first line of code, with
//! our own answers where the design decided otherwise (`ours.json`).

mod common;

use arabic::layout::{Flips, Kind, Options, Row, lay_out};
use arabic::regions::{RegionKind, regions};
use arabic::side::Side;
use grid::Screen;
use serde_json::Value;

/// The side of every text region of a row, as letters.
fn sides(screen: &Screen, rows: &[Row], index: usize) -> String {
    regions(&screen.lines[index])
        .into_iter()
        .filter(|region| region.kind == RegionKind::Text)
        .map(|region| {
            let flows = |stretch: &arabic::layout::Stretch| {
                stretch.kind == Kind::Flow && stretch.cells == region.cells
            };
            if rows[index].stretches.iter().any(flows) {
                'R'
            } else {
                'L'
            }
        })
        .collect()
}

fn check(case: &Value, ours: &Value) {
    let id = &case["id"];
    let text = |name: &str| case[name].as_str().unwrap_or_default();
    let cols = ours["cols"].as_u64().unwrap_or(80);
    let input = text("input").replace('\n', "\r\n");
    let mut screen = common::screen(
        input.as_bytes(),
        u16::try_from(cols).expect("a small width"),
        12,
    );
    screen.as_received = ours["as_received"] == true;
    let mut flips = Flips::new();
    if ours["flip"] == true {
        flips.insert(screen.ids[0], Side::Right);
    }
    let rows = lay_out(
        &screen,
        &Options {
            flips: &flips,
            listing: &[],
            cut: None,
            cursor: None,
        },
    );

    // The engine may have wrapped the input into more rows.
    let used = screen
        .lines
        .iter()
        .rposition(|line| !line.text.trim().is_empty());
    let count = used.map_or(1, |last| last + 1);
    let found: Vec<String> = (0..count)
        .map(|index| sides(&screen, &rows, index))
        .collect();
    if let Some(wanted) = ours["sides"].as_array() {
        assert_eq!(&found[..wanted.len().min(count)], wanted, "case {id}");
    } else {
        let wanted = if text("alignment") == "Right" {
            'R'
        } else {
            'L'
        };
        for row in &found {
            assert!(row.chars().all(|side| side == wanted), "case {id}: {row}");
        }
    }

    if ours["copy"] != false {
        let received: String = screen
            .lines
            .iter()
            .map(|line| {
                let end = if line.wraps { "" } else { "\n" };
                format!("{}{end}", line.text)
            })
            .collect();
        for part in text("expected_copy").lines() {
            assert!(received.contains(part), "case {id}: {part:?} was received");
        }
    }
}

#[test]
fn every_case_is_checked_or_skipped_for_a_reason() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("cases.json")).expect("the cases are JSON");
    let ours: Value = serde_json::from_str(include_str!("ours.json")).expect("ours are JSON");
    let (mut checked, mut skipped) = (0, 0);
    for case in &cases {
        let ours = &ours[case["id"].to_string()];
        if ours["skip"].is_string() {
            skipped += 1;
        } else {
            check(case, ours);
            checked += 1;
        }
    }
    println!("{checked} checked, {skipped} skipped");
    assert_eq!((checked, skipped), (50, 14));
}
