//! What is left of a subscription, from Claude Code's own words.

/// How much of one allowance is used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    /// What Claude Code calls it, such as `session` or `week (all models)`.
    pub name: String,
    /// In percent.
    pub used: u8,
    /// When it begins anew, in Claude Code's words. Empty when it doesn't say.
    pub resets: String,
}

/// The limits in the answer to `/usage`, in its order.
#[must_use]
pub fn limits(answer: &str) -> Vec<Limit> {
    answer.lines().filter_map(limit).collect()
}

fn limit(line: &str) -> Option<Limit> {
    let (name, rest) = line.trim().strip_prefix("Current ")?.split_once(": ")?;
    let (used, rest) = rest.split_once("% used")?;
    let used: u8 = used.trim().parse().ok()?;
    let resets = rest.split_once("resets ").map_or("", |(_, when)| when);
    (used <= 100).then(|| Limit {
        name: name.to_owned(),
        used,
        resets: resets.trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_limits_are_read() {
        let answer = "You are using your subscription\n\n\
            Current session: 1% used · 7m of 5h · resets Dec 29, 4:20pm (Asia/Damascus)\n\
            Current week (all models): 48% used · day 7 of 7 · resets Dec 29, 8pm (Asia/Damascus)\n\
            Current week (Sonnet): 0% used\n\nWhat's contributing: 90% used";
        let limit = |name: &str, used, resets: &str| Limit {
            name: name.into(),
            used,
            resets: resets.into(),
        };
        assert_eq!(
            limits(answer),
            [
                limit("session", 1, "Dec 29, 4:20pm (Asia/Damascus)"),
                limit("week (all models)", 48, "Dec 29, 8pm (Asia/Damascus)"),
                limit("week (Sonnet)", 0, ""),
            ]
        );
    }

    #[test]
    fn other_words_are_no_limits() {
        for answer in [
            "",
            "Current session: unknown",
            "Current session: 300% used",
            "Current session 4% used",
            "Not logged in · Please run /login",
        ] {
            assert_eq!(limits(answer), [], "{answer}");
        }
    }
}
