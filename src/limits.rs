//! Plan limits, as Claude Code's own `/usage` command reports them.
//! Claude Code talks to Anthropic; cctabs only reads the text it prints.

use serde::Deserialize;

#[derive(Debug, PartialEq)]
pub struct Limit {
    /// Such as `session` or `week (all models)`.
    name: String,
    /// Such as `4%`.
    used: String,
    /// Such as `Jan 1 at 8am`. Empty if nothing has been used yet.
    resets: String,
}

#[derive(Deserialize)]
struct Output {
    #[serde(default)]
    is_error: bool,
    #[serde(default)]
    result: String,
}

/// Read what `claude -p /usage --output-format json` printed.
/// The error is a short reason to show in place of the limits.
pub fn parse(json: &[u8]) -> Result<Vec<Limit>, String> {
    let Ok(output) = serde_json::from_slice::<Output>(json) else {
        return Err("Claude Code gave no answer".to_owned());
    };
    if output.is_error {
        let reason = output.result.lines().next().unwrap_or_default();
        return Err(reason.chars().take(100).collect());
    }
    let limits: Vec<_> = output.result.lines().filter_map(parse_line).collect();
    if limits.is_empty() {
        return Err("no plan limits found. Is it signed in with a Claude plan?".to_owned());
    }
    Ok(limits)
}

/// `Current session: 4% used · 56m of 5h · resets Jan 1 at 8am (Asia/Dhaka)`
fn parse_line(line: &str) -> Option<Limit> {
    let (name, rest) = line.trim().strip_prefix("Current ")?.split_once(": ")?;
    let mut parts = rest.split(" · ");
    let used = parts.next()?.strip_suffix(" used")?;
    let resets = parts
        .find_map(|p| p.strip_prefix("resets "))
        .unwrap_or_default();
    // The time zone is this Mac's own, so leave it out.
    let resets = resets.split(" (").next().unwrap_or_default();
    Some(Limit {
        name: name.to_owned(),
        used: used.to_owned(),
        resets: resets.to_owned(),
    })
}

pub fn table(accounts: &[(String, Result<Vec<Limit>, String>)]) -> String {
    let mut text = format!("{:<16} {:<20} {:>5}  Resets\n", "Account", "Limit", "Used");
    for (account, limits) in accounts {
        match limits {
            Ok(limits) => {
                for l in limits {
                    let row = format!("{account:<16} {:<20} {:>5}  {}", l.name, l.used, l.resets);
                    text += row.trim_end();
                    text += "\n";
                }
            }
            Err(reason) => text += &format!("{account:<16} not available: {reason}\n"),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_limits() {
        let json = r#"{"is_error":false,"result":"You are using your subscription\n\nCurrent session: 0% used\nCurrent week (all models): 19% used · day 5 of 7 · resets Jan 3 at 1pm (Asia/Dhaka)\n\nLast 24h · 7 requests"}"#;
        let got: Vec<_> = parse(json.as_bytes())
            .unwrap()
            .into_iter()
            .map(|l| [l.name, l.used, l.resets])
            .collect();
        assert_eq!(
            got,
            [
                ["session", "0%", ""],
                ["week (all models)", "19%", "Jan 3 at 1pm"]
            ]
        );
    }

    #[test]
    fn explains_missing_limits() {
        let failed = br#"{"is_error":true,"result":"Not logged in\nmore"}"#;
        assert_eq!(parse(failed).unwrap_err(), "Not logged in");
        assert!(parse(br#"{"result":"Something new"}"#).is_err());
        assert!(parse(b"not json").is_err());
    }
}
