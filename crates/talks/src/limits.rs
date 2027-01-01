//! How much of its limits a program has used. Codex writes it beside each answer,
//! Antigravity says it when it is asked. Claude Code is asked in its own crate.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::{Duration, SystemTime};

use claude::{Asker, hear, seconds};
use memchr::memmem;
use serde_json::Value;

use crate::codex;

/// How long an answer may take.
const LONGEST: Duration = Duration::from_secs(20);
/// The newest word stands this near the end of a record. What the last step printed
/// may come behind it.
const NEAR: u64 = 256 * 1024;
/// So many of the newest records are looked at. One may be from a run that ended
/// before it heard of any limit.
const RECORDS: usize = 4;

/// How long an allowance lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Window {
    /// Five hours.
    Session,
    /// Seven days.
    Week,
}

/// How much of one allowance is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    /// Which one.
    pub window: Window,
    /// In percent.
    pub used: u8,
    /// When it begins anew, in seconds since 1970.
    pub renews: i64,
}

/// What Codex wrote down last, and when that was. Nothing from before `since`.
#[must_use]
pub fn limits_of_codex(home: &Path, since: SystemTime) -> Option<(Vec<Limit>, i64)> {
    let files = codex::all(home).into_iter().filter_map(|(_, file)| {
        let changed = std::fs::metadata(&file).ok()?.modified().ok()?;
        // A packed one is old.
        let plain = file.extension().is_some_and(|kind| kind == "jsonl");
        (plain && changed >= since).then_some((changed, file))
    });
    let mut files: Vec<_> = files.collect();
    files.sort_unstable_by(|one, other| other.cmp(one));
    let newest = files.iter().take(RECORDS);
    newest
        .filter_map(|(_, file)| last_in(&end_of(file)?))
        .max_by_key(|(_, at)| *at)
}

fn end_of(file: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(file).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(NEAR))).ok()?;
    let mut end = Vec::new();
    file.take(NEAR).read_to_end(&mut end).ok()?;
    Some(end)
}

fn last_in(record: &[u8]) -> Option<(Vec<Limit>, i64)> {
    let mut lines = record.rsplit(|byte| *byte == b'\n');
    lines.find_map(|line| {
        memmem::find(line, br#""rate_limits""#)?;
        let line: Value = serde_json::from_slice(line).ok()?;
        let told = &line["payload"]["rate_limits"];
        // Some models have limits of their own beside these.
        if line["type"] != "event_msg" || told["limit_id"].as_str().is_some_and(|id| id != "codex")
        {
            return None;
        }
        let limit = |one: &Value| {
            Some(Limit {
                window: match one["window_minutes"].as_i64()? {
                    270..=330 => Window::Session,
                    9_000..=10_800 => Window::Week,
                    _ => return None,
                },
                used: percent(one["used_percent"].as_f64()?)?,
                renews: one["resets_at"].as_i64()?,
            })
        };
        let found = [&told["primary"], &told["secondary"]];
        let mut found: Vec<_> = found.into_iter().filter_map(limit).collect();
        found.sort_unstable_by_key(|limit| limit.window);
        let at = seconds(line["timestamp"].as_str()?)?;
        (!found.is_empty()).then_some((found, at))
    })
}

/// Asks Antigravity. That reaches no model and begins no conversation. `None` when no
/// answer came.
#[must_use]
pub fn ask_antigravity(asker: &Asker, goes_on: impl Fn() -> bool) -> Option<Vec<Limit>> {
    let mut command = asker.command()?;
    command
        .args(["usage", "--json"])
        // A question is no moment to install a new version.
        .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true");
    let found = in_answer(&hear(command, LONGEST, goes_on)?);
    (!found.is_empty()).then_some(found)
}

/// Where several groups of models have their own, the one that is used most counts.
fn in_answer(answer: &str) -> Vec<Limit> {
    let answer: Value = serde_json::from_str(answer).unwrap_or_default();
    let groups = answer["command"]["data"]["groups"].as_array();
    let buckets = groups.into_iter().flatten();
    let buckets = buckets.filter_map(|group| group["buckets"].as_array());
    let limits = buckets.flatten().filter_map(|bucket| {
        Some(Limit {
            window: match bucket["window"].as_str()? {
                "5h" => Window::Session,
                "weekly" => Window::Week,
                _ => return None,
            },
            used: percent(100.0 - bucket["remaining_fraction"].as_f64()? * 100.0)?,
            renews: seconds(bucket["reset_time"].as_str()?)?,
        })
    });
    let mut limits: Vec<_> = limits.collect();
    limits.sort_by_key(|limit| (limit.window, std::cmp::Reverse(limit.used)));
    limits.dedup_by_key(|limit| limit.window);
    limits
}

fn percent(share: f64) -> Option<u8> {
    let whole = (0.0..=100.0).contains(&share).then(|| share.round())?;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it lies between 0 and 100"
    )]
    Some(whole as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "01a2d10b-0000-7000-8000-123456789ab";

    fn limit(window: Window, used: u8, renews: i64) -> Limit {
        Limit {
            window,
            used,
            renews,
        }
    }

    fn told(second: u32, limits: &str) -> String {
        format!(
            r#"{{"timestamp":"2027-01-01T10:00:{second:02}.000Z","type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{limits}}}}}"#
        ) + "\n"
    }

    fn of(id: &str, five_hours: f64, week: f64) -> String {
        format!(
            r#"{{"limit_id":{id},"primary":{{"used_percent":{five_hours},"window_minutes":300,"resets_at":1798900000}},"secondary":{{"used_percent":{week},"window_minutes":10080,"resets_at":1799400000}}}}"#
        )
    }

    #[test]
    fn codex_wrote_down_what_is_used() {
        let home = tempfile::tempdir().expect("a folder");
        let day = home.path().join("sessions/2027/01/01");
        std::fs::create_dir_all(&day).expect("a folder");
        let write = |last: u32, text: String| {
            let name = format!("rollout-2027-01-01T10-00-0{last}-{ID}{last}.jsonl");
            std::fs::write(day.join(name), text).expect("written");
        };
        let found = |since| limits_of_codex(home.path(), since);
        assert_eq!(found(SystemTime::UNIX_EPOCH), None);
        // Nothing is known yet, it is damaged, or it is about one model.
        write(1, told(1, "null") + "\"rate_limits\" {\n");
        write(2, told(9, &of("\"another\"", 90.0, 90.0)));
        assert_eq!(found(SystemTime::UNIX_EPOCH), None);
        let usual = of("\"codex\"", 12.4, 47.5);
        write(
            3,
            told(2, &of("\"codex\"", 1.0, 2.0)) + &told(3, &usual) + &told(4, "null"),
        );
        let at = seconds("2027-01-01T10:00:03Z").expect("a time");
        let all = vec![
            limit(Window::Session, 12, 1_798_900_000),
            limit(Window::Week, 48, 1_799_400_000),
        ];
        assert_eq!(found(SystemTime::UNIX_EPOCH), Some((all.clone(), at)));
        // The newest word counts, whichever file was written last.
        write(4, told(1, &of("null", 3.0, 4.0)));
        assert_eq!(found(SystemTime::UNIX_EPOCH), Some((all, at)));
        let later = SystemTime::now() + Duration::from_secs(60);
        assert_eq!(found(later), None);
    }

    #[test]
    fn what_cannot_be_is_left_out() {
        let week = r#""secondary":{"used_percent":5,"window_minutes":10080,"resets_at":7}"#;
        for odd in [
            r#""primary":null"#,
            r#""primary":{"used_percent":300,"window_minutes":300,"resets_at":7}"#,
            r#""primary":{"used_percent":3,"window_minutes":60,"resets_at":7}"#,
            r#""primary":{"used_percent":3,"window_minutes":300}"#,
        ] {
            let found = last_in(told(1, &format!("{{{odd},{week}}}")).as_bytes());
            let found = found.map(|(limits, _)| limits);
            assert_eq!(found, Some(vec![limit(Window::Week, 5, 7)]), "{odd}");
        }
    }

    #[test]
    fn antigravity_says_what_is_left() {
        let bucket = |window: &str, left: f64| {
            format!(
                r#"{{"id":"x","window":"{window}","remaining_fraction":{left},"reset_time":"2027-01-08T00:16:09Z"}}"#
            )
        };
        let groups = |groups: &[String]| {
            let groups: Vec<_> = { groups.iter() }
                .map(|buckets| format!(r#"{{"name":"x","buckets":[{buckets}]}}"#))
                .collect();
            let groups = groups.join(",");
            format!(r#"{{"command":{{"name":"usage","data":{{"groups":[{groups}]}}}}}}"#)
        };
        let one = bucket("weekly", 0.9) + "," + &bucket("5h", 0.979_733);
        let other = bucket("weekly", 0.25) + "," + &bucket("daily", 0.1);
        let renews = seconds("2027-01-08T00:16:09Z").expect("a time");
        assert_eq!(
            in_answer(&groups(&[one, other])),
            [
                limit(Window::Session, 2, renews),
                limit(Window::Week, 75, renews),
            ]
        );
        for odd in ["", "{}", "please log in", r#"{"command":{"data":null}}"#] {
            assert_eq!(in_answer(odd), [], "{odd}");
        }
        assert_eq!(in_answer(&groups(&[bucket("5h", 1.5)])), []);
    }
}
