//! Text that the user's shell evaluates. It has to work in zsh and in the
//! old bash 3.2 that ships with macOS.

use anyhow::{bail, Context, Result};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// A program can't change its parent shell, so `cctabs use` is a shell
/// function that evaluates what the hidden `cctabs __env` command prints.
/// Flags such as `use --help` go straight to the program.
pub const HOOK: &str = r#"cctabs() {
  if [ "${1-}" = use ] && [ "$#" -eq 2 ] && [ "${2#-}" = "$2" ]; then
    local __cctabs_out
    __cctabs_out="$(command cctabs __env "$2")" || return $?
    eval "$__cctabs_out"
  else
    command cctabs "$@"
  fi
}
"#;

/// Shell code that points the tab at an account.
pub fn exports(name: &str, dir: Option<&Path>) -> Result<String> {
    let config = match dir {
        Some(dir) => {
            let dir = dir
                .to_str()
                .context("the account folder's path is not valid UTF-8")?;
            format!("export CLAUDE_CONFIG_DIR={}\n", quote(dir))
        }
        None => "unset CLAUDE_CONFIG_DIR\n".to_owned(),
    };
    Ok(format!("{config}export CCTABS_ACCOUNT={}\n", quote(name)))
}

/// The login shell, if cctabs supports it.
pub fn detect() -> Result<&'static str> {
    let shell = std::env::var_os("SHELL").unwrap_or_default();
    match Path::new(&shell).file_name().and_then(|n| n.to_str()) {
        Some("zsh") => Ok("zsh"),
        Some("bash") => Ok("bash"),
        _ => bail!("could not tell whether you use zsh or bash. Run `cctabs setup zsh` or `cctabs setup bash`"),
    }
}

/// The file the shell reads when a new tab opens.
pub fn startup_file(shell: &str) -> Result<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
    let home = PathBuf::from(var("HOME").context("HOME is not set")?);
    if shell == "zsh" {
        return Ok(var("ZDOTDIR").map_or(home, PathBuf::from).join(".zshrc"));
    }
    // bash reads only the first of these that exists, so creating
    // .bash_profile could stop it from reading the user's .profile.
    let files = [".bash_profile", ".bash_login", ".profile"].map(|f| home.join(f));
    let found = files.iter().find(|f| f.exists()).unwrap_or(&files[0]);
    Ok(found.clone())
}

/// Append the setup line. Returns false if the file already has one.
pub fn install(shell: &str, path: &Path) -> Result<bool> {
    // Bytes, because a startup file doesn't have to be valid UTF-8.
    let old = match fs::read(path) {
        Ok(old) => old,
        Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e).with_context(|| format!("could not read {}", path.display())),
    };
    let loaded = String::from_utf8_lossy(&old)
        .lines()
        .any(|l| !l.trim_start().starts_with('#') && l.contains("cctabs init "));
    if loaded {
        return Ok(false);
    }
    let gap = if old.is_empty() || old.ends_with(b"\n") {
        ""
    } else {
        "\n"
    };
    // Appending keeps the rest of the file, its permissions and any symlink.
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| f.write_all(format!("{gap}eval \"$(cctabs init {shell})\"\n").as_bytes()))
        .with_context(|| format!("could not write {}", path.display()))?;
    Ok(true)
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn quoting() {
        assert_eq!(quote("/a b/$(x)"), "'/a b/$(x)'");
        assert_eq!(quote("it's"), r"'it'\''s'");
    }
}
