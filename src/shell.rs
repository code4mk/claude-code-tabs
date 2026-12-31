//! Text that the user's shell evaluates. It has to work in zsh and in the
//! old bash 3.2 that ships with macOS.

use anyhow::{Context, Result};
use std::path::Path;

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
