//! Where accounts live on disk.
//!
//! Each account is a folder in `~/.cctabs/accounts/`. Claude Code uses that
//! folder as its config directory and keeps the login there (or, on macOS, in
//! a Keychain entry tied to the folder's path). cctabs never reads the login.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The login you already had in `~/.claude`, before installing cctabs.
pub const DEFAULT: &str = "default";

#[derive(Default, Serialize, Deserialize)]
struct Config {
    /// Account that new tabs start with.
    default: Option<String>,
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn open() -> Result<Self> {
        let root = match std::env::var_os("CCTABS_HOME").filter(|v| !v.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => {
                PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?).join(".cctabs")
            }
        };
        if !root.is_absolute() {
            bail!("CCTABS_HOME must be an absolute path");
        }
        Ok(Self { root })
    }

    fn accounts_dir(&self) -> PathBuf {
        self.root.join("accounts")
    }

    /// Config folder for an account, or `None` for the original `~/.claude`.
    /// Fails if the account doesn't exist.
    pub fn dir(&self, name: &str) -> Result<Option<PathBuf>> {
        if name == DEFAULT {
            return Ok(None);
        }
        validate(name)?;
        let dir = self.accounts_dir().join(name);
        if !dir.is_dir() {
            bail!("no account named '{name}'. See `cctabs ls`, or run `cctabs add {name}`");
        }
        Ok(Some(dir))
    }

    /// Where Claude Code keeps an account's files, including `~/.claude`.
    pub fn config_dir(&self, name: &str) -> Result<PathBuf> {
        match self.dir(name)? {
            Some(dir) => Ok(dir),
            None => Ok(
                PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?).join(".claude"),
            ),
        }
    }

    /// All account names, with `default` first.
    pub fn names(&self) -> Result<Vec<String>> {
        let mut names = Vec::new();
        match fs::read_dir(self.accounts_dir()) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry?;
                    if let Some(name) = entry.file_name().to_str() {
                        if validate(name).is_ok() && entry.path().is_dir() {
                            names.push(name.to_owned());
                        }
                    }
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e).context("could not read the accounts folder"),
        }
        names.sort();
        names.insert(0, DEFAULT.to_owned());
        Ok(names)
    }

    pub fn create(&self, name: &str) -> Result<PathBuf> {
        if name == DEFAULT {
            bail!("'default' is your original ~/.claude login, so pick another name");
        }
        validate(name)?;
        let parent = self.accounts_dir();
        private_dir(true)
            .create(&parent)
            .with_context(|| format!("could not create {}", parent.display()))?;
        let dir = parent.join(name);
        match private_dir(false).create(&dir) {
            Ok(()) => Ok(dir),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                bail!("account '{name}' already exists. To sign in again: `cctabs login {name}`")
            }
            Err(e) => Err(e).with_context(|| format!("could not create {}", dir.display())),
        }
    }

    /// Delete an account's folder: its settings and session history.
    pub fn delete(&self, name: &str) -> Result<()> {
        let dir = self
            .dir(name)?
            .context("the default account can't be removed")?;
        fs::remove_dir_all(&dir).with_context(|| format!("could not delete {}", dir.display()))?;
        if self.default_account()? == name {
            self.set_default(DEFAULT)?;
        }
        Ok(())
    }

    pub fn default_account(&self) -> Result<String> {
        Ok(self.config()?.default.unwrap_or_else(|| DEFAULT.to_owned()))
    }

    pub fn set_default(&self, name: &str) -> Result<()> {
        self.dir(name)?;
        let mut config = self.config()?;
        config.default = Some(name.to_owned());

        private_dir(true).create(&self.root)?;
        let path = self.config_path();
        // Write to a temporary file, then rename, so a crash can't leave half a file.
        let tmp = self
            .root
            .join(format!("config.toml.{}", std::process::id()));
        fs::write(&tmp, toml::to_string(&config)?)?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
        fs::rename(&tmp, &path).with_context(|| format!("could not write {}", path.display()))
    }

    fn config_path(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    fn config(&self) -> Result<Config> {
        let path = self.config_path();
        match fs::read_to_string(&path) {
            Ok(text) => {
                toml::from_str(&text).with_context(|| format!("{} is not valid", path.display()))
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e).with_context(|| format!("could not read {}", path.display())),
        }
    }

    /// The account this tab uses, or `None` if `CLAUDE_CONFIG_DIR` points
    /// somewhere cctabs doesn't manage.
    pub fn current(&self) -> Result<Option<String>> {
        let Some(active) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) else {
            return Ok(Some(DEFAULT.to_owned()));
        };
        for name in self.names()? {
            if self.dir(&name)?.as_deref() == Some(Path::new(&active)) {
                return Ok(Some(name));
            }
        }
        Ok(None)
    }
}

fn private_dir(recursive: bool) -> fs::DirBuilder {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(recursive).mode(0o700);
    builder
}

/// Lowercase only, because macOS treats `Work` and `work` as the same folder.
fn validate(name: &str) -> Result<()> {
    let ok = name.len() <= 32
        && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !ok {
        bail!("'{name}' is not a valid name. Use up to 32 lowercase letters, digits, - or _, starting with a letter or digit");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn names() {
        for good in ["work", "client-a", "me_2", "1"] {
            assert!(validate(good).is_ok(), "{good}");
        }
        for bad in [
            "", "Work", "../x", "a/b", ".hidden", "-x", "a b", "a;b", "$(x)",
        ] {
            assert!(validate(bad).is_err(), "{bad}");
        }
        assert!(validate(&"a".repeat(33)).is_err());
    }
}
