//! Token usage, added up from the session logs Claude Code keeps in each
//! account's `projects` folder. Only the counts are used, not the messages.

use anyhow::{Context, Result};
use chrono::{DateTime, Local, NaiveDate};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, ErrorKind};
use std::ops::AddAssign;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct Tokens {
    #[serde(rename = "input_tokens")]
    input: u64,
    #[serde(rename = "output_tokens")]
    output: u64,
    #[serde(rename = "cache_creation_input_tokens")]
    cache_write: u64,
    #[serde(rename = "cache_read_input_tokens")]
    cache_read: u64,
}

impl AddAssign for Tokens {
    fn add_assign(&mut self, o: Self) {
        self.input += o.input;
        self.output += o.output;
        self.cache_write += o.cache_write;
        self.cache_read += o.cache_read;
    }
}

impl Tokens {
    fn max(self, o: Self) -> Self {
        Self {
            input: self.input.max(o.input),
            output: self.output.max(o.output),
            cache_write: self.cache_write.max(o.cache_write),
            cache_read: self.cache_read.max(o.cache_read),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    #[serde(rename = "type")]
    kind: String,
    timestamp: DateTime<Local>,
    session_id: Option<String>,
    request_id: Option<String>,
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    usage: Tokens,
}

/// Sessions and tokens for a day, an account or everything.
#[derive(Default)]
pub struct Total {
    sessions: HashSet<String>,
    tokens: Tokens,
}

impl Total {
    pub fn add(&mut self, other: &Self) {
        self.sessions.extend(other.sessions.iter().cloned());
        self.tokens += other.tokens;
    }
}

pub type Days = BTreeMap<NaiveDate, Total>;

/// Usage per local day, starting from `since`.
pub fn read(config_dir: &Path, since: NaiveDate) -> Result<Days> {
    let mut files = Vec::new();
    find_logs(&config_dir.join("projects"), since, &mut files)?;

    // One reply is logged as several lines that repeat its usage, and a
    // resumed session can repeat earlier replies, so count each reply once.
    let mut replies: HashMap<(String, String), (NaiveDate, String, Tokens)> = HashMap::new();
    let mut days = Days::new();
    for path in files {
        let file = match File::open(&path) {
            Ok(file) => file,
            // Claude Code can delete an old log while we are reading.
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e).with_context(|| format!("could not read {}", path.display())),
        };
        let mut reader = BufReader::with_capacity(1 << 16, file);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let n = reader
                .read_until(b'\n', &mut buf)
                .with_context(|| format!("could not read {}", path.display()))?;
            if n == 0 {
                break;
            }
            // Other kinds of lines, or one still being written, don't parse.
            let Ok(line) = serde_json::from_slice::<Line>(&buf) else {
                continue;
            };
            if line.kind != "assistant" {
                continue;
            }
            let day = line.timestamp.date_naive();
            let session = line.session_id.unwrap_or_default();
            let tokens = line.message.usage;
            match (line.message.id, line.request_id) {
                (Some(id), Some(request)) => {
                    replies
                        .entry((id, request))
                        .and_modify(|r| {
                            r.2 = r.2.max(tokens);
                            if day < r.0 {
                                r.0 = day;
                                r.1.clone_from(&session);
                            }
                        })
                        .or_insert((day, session, tokens));
                }
                // Without both ids this is an error notice, not a real reply.
                _ => continue,
            }
        }
    }
    for (day, session, tokens) in replies.into_values() {
        if day >= since {
            let total = days.entry(day).or_default();
            total.sessions.insert(session);
            total.tokens += tokens;
        }
    }
    Ok(days)
}

/// Collect `.jsonl` files changed since `since`, including subagents' logs.
fn find_logs(dir: &Path, since: NaiveDate, files: &mut Vec<PathBuf>) -> Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("could not read {}", dir.display())),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            find_logs(&path, since, files)?;
        } else if path.extension().is_some_and(|x| x == "jsonl") {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| DateTime::<Local>::from(t).date_naive() < since);
            if !old {
                files.push(path);
            }
        }
    }
    Ok(())
}

/// A table with one row per label.
pub fn table<'a>(heading: &str, rows: impl IntoIterator<Item = (String, &'a Total)>) -> String {
    let mut text = format!(
        "{heading:<16} {:>8} {:>8} {:>8} {:>11} {:>10}\n",
        "Sessions", "Input", "Output", "Cache write", "Cache read"
    );
    for (label, total) in rows {
        let t = &total.tokens;
        text += &format!(
            "{label:<16} {:>8} {:>8} {:>8} {:>11} {:>10}\n",
            total.sessions.len(),
            short(t.input),
            short(t.output),
            short(t.cache_write),
            short(t.cache_read)
        );
    }
    text
}

/// 950, 1.2K, 3.4M, 5.6B
fn short(n: u64) -> String {
    let mut value = n as f64;
    if n < 1000 {
        return n.to_string();
    }
    for unit in ["K", "M"] {
        value /= 1000.0;
        // 999.95 and up would round to 1000.0.
        if value < 999.95 {
            return format!("{value:.1}{unit}");
        }
    }
    format!("{:.1}B", value / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::short;

    #[test]
    fn short_numbers() {
        for (n, want) in [
            (0, "0"),
            (999, "999"),
            (1000, "1.0K"),
            (999_949, "999.9K"),
            (999_999, "1.0M"),
            (2_500_000_000, "2.5B"),
        ] {
            assert_eq!(short(n), want);
        }
    }
}
