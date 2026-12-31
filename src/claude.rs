//! Starting the real `claude` program as a given account.

use anyhow::{anyhow, Result};
use std::ffi::OsString;
use std::io::{Error, ErrorKind, Read};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Variables that make Claude Code ignore the account's own login.
const OVERRIDES: &[&str] = &[
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "ANTHROPIC_PROFILE",
    "ANTHROPIC_FEDERATION_RULE_ID",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
];

/// Which of those variables are set right now.
pub fn active_overrides() -> Vec<&'static str> {
    OVERRIDES
        .iter()
        .copied()
        .filter(|v| std::env::var_os(v).is_some_and(|x| !x.is_empty()))
        .collect()
}

/// `claude`, set up for an account. The original `~/.claude` account keeps
/// your environment as it is; other accounts drop the overriding variables.
fn command(name: &str, dir: Option<&Path>, keep_env: bool) -> Command {
    let program = std::env::var_os("CCTABS_CLAUDE")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| OsString::from("claude"));
    let mut cmd = Command::new(program);
    cmd.env("CCTABS_ACCOUNT", name);
    match dir {
        Some(dir) => {
            cmd.env("CLAUDE_CONFIG_DIR", dir);
            if !keep_env {
                for var in OVERRIDES {
                    cmd.env_remove(var);
                }
            }
        }
        None => {
            cmd.env_remove("CLAUDE_CONFIG_DIR");
        }
    }
    cmd
}

/// Replace this process with `claude`. Only returns if that fails.
pub fn exec(name: &str, dir: Option<&Path>, keep_env: bool, args: &[OsString]) -> anyhow::Error {
    explain(command(name, dir, keep_env).args(args).exec())
}

/// Run `claude auth <action>` and report whether it succeeded.
pub fn auth(name: &str, dir: Option<&Path>, action: &str) -> Result<bool> {
    let status = command(name, dir, false)
        .args(["auth", action])
        .status()
        .map_err(explain)?;
    Ok(status.success())
}

/// Run Claude Code's `/usage` command, which uses no tokens, and return the
/// JSON it prints. The error is a short reason to show to the user.
pub fn usage(name: &str, dir: Option<&Path>, cwd: &Path) -> Result<Vec<u8>, String> {
    const TIMEOUT: Duration = Duration::from_secs(20);
    let mut cmd = command(name, dir, false);
    // Not the current folder, so a project's own settings aren't loaded.
    if cwd.is_dir() {
        cmd.current_dir(cwd);
    }
    let mut child = cmd
        .args(["-p", "/usage", "--output-format", "json"])
        .arg("--no-session-persistence")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| explain(e).to_string())?;

    // The answer is small enough to wait in the pipe until claude exits.
    let start = Instant::now();
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Claude Code took too long to answer".to_owned());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut json = Vec::new();
    if let Some(mut stdout) = child.stdout.take() {
        stdout.read_to_end(&mut json).map_err(|e| e.to_string())?;
    }
    Ok(json)
}

fn explain(e: Error) -> anyhow::Error {
    if e.kind() == ErrorKind::NotFound {
        anyhow!(
            "could not find `claude`. Install Claude Code, or set CCTABS_CLAUDE to its full path"
        )
    } else {
        anyhow!("could not start claude: {e}")
    }
}
