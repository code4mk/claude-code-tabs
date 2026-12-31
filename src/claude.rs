//! Starting the real `claude` program as a given account.

use anyhow::{anyhow, Result};
use std::ffi::OsString;
use std::io::{Error, ErrorKind};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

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

fn explain(e: Error) -> anyhow::Error {
    if e.kind() == ErrorKind::NotFound {
        anyhow!(
            "could not find `claude`. Install Claude Code, or set CCTABS_CLAUDE to its full path"
        )
    } else {
        anyhow!("could not start claude: {e}")
    }
}
