mod claude;
mod limits;
mod shell;
mod store;
mod usage;

use anyhow::{bail, Result};
use clap::{Parser, Subcommand, ValueEnum};
use std::ffi::OsString;
use std::io::{self, Write};
use store::{Store, DEFAULT};

/// Use a different Claude Code account in every terminal tab.
#[derive(Parser)]
#[command(name = "cctabs", version)]
struct Cli {
    /// With no command, lists your accounts
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Create an account and sign in to it
    Add {
        name: String,
        /// Create it without signing in yet
        #[arg(long)]
        no_login: bool,
    },
    /// Sign in to an account again
    Login { name: String },
    /// List accounts
    #[command(visible_alias = "list")]
    Ls,
    /// Use an account in this tab
    Use { name: String },
    /// Start claude once as an account, without changing the tab
    Run {
        /// Keep variables such as ANTHROPIC_API_KEY that override the login
        #[arg(long)]
        keep_env: bool,
        name: String,
        /// Arguments for claude
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<OsString>,
    },
    /// Show the account this tab uses
    Current,
    /// Show plan limits and tokens used by day, for all accounts or just one
    Usage {
        name: Option<String>,
        /// How many days of tokens to show, counting today
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u16).range(1..=3650))]
        days: u16,
    },
    /// Show or set the account new tabs start with
    Default { name: Option<String> },
    /// Sign out of an account and delete its settings and history
    Rm {
        name: String,
        /// Don't ask for confirmation
        #[arg(short, long)]
        yes: bool,
        /// Delete the folder even if signing out isn't possible
        #[arg(long)]
        skip_logout: bool,
    },
    /// Add the shell setup to your shell's startup file
    Setup {
        /// Defaults to your login shell
        shell: Option<Shell>,
    },
    /// Print the shell setup, for ~/.zshrc or ~/.bash_profile
    Init { shell: Shell },
    /// Used by the shell function
    #[command(name = "__env", hide = true)]
    Env { name: String },
}

#[derive(Clone, Copy, ValueEnum)]
enum Shell {
    Zsh,
    Bash,
}

fn main() {
    if let Err(e) = run(Cli::parse().command.unwrap_or(Cmd::Ls)) {
        eprintln!("cctabs: {e:#}");
        std::process::exit(1);
    }
}

fn run(cmd: Cmd) -> Result<()> {
    let store = Store::open()?;
    match cmd {
        Cmd::Add { name, no_login } => {
            store.create(&name)?;
            println!("Created account '{name}'.");
            if no_login {
                println!("Sign in later with: cctabs login {name}");
            } else {
                login(&store, &name)?;
            }
        }
        Cmd::Login { name } => login(&store, &name)?,
        Cmd::Ls => list(&store)?,
        Cmd::Use { name } => {
            store.dir(&name)?;
            bail!(
                "the shell setup isn't loaded in this tab, so the account can't be changed.\n\
                 Run `cctabs setup`, then open a new tab."
            );
        }
        Cmd::Env { name } => {
            let dir = store.dir(&name)?;
            print!("{}", shell::exports(&name, dir.as_deref())?);
            eprintln!("This tab now uses '{name}'. Claude sessions already running don't change.");
            let overrides = claude::active_overrides();
            if name != DEFAULT && !overrides.is_empty() {
                eprintln!(
                    "Warning: this overrides the account's login: {vars}\nTo clear it, run: unset {vars}",
                    vars = overrides.join(" ")
                );
            }
        }
        Cmd::Run {
            keep_env,
            name,
            args,
        } => {
            let dir = store.dir(&name)?;
            let overrides = claude::active_overrides();
            if name != DEFAULT && !keep_env && !overrides.is_empty() {
                eprintln!(
                    "cctabs: ignoring {} for this run, so '{name}' is used (--keep-env to keep)",
                    overrides.join(", ")
                );
            }
            return Err(claude::exec(&name, dir.as_deref(), keep_env, &args));
        }
        Cmd::Current => match store.current()? {
            Some(name) => println!("{name}"),
            None => bail!("CLAUDE_CONFIG_DIR points to a folder that cctabs doesn't manage"),
        },
        Cmd::Usage { name, days } => show_usage(&store, name, days)?,
        Cmd::Default { name: None } => println!("{}", store.default_account()?),
        Cmd::Default { name: Some(name) } => {
            store.set_default(&name)?;
            println!("New tabs will start with '{name}'.");
        }
        Cmd::Rm {
            name,
            yes,
            skip_logout,
        } => remove(&store, &name, yes, skip_logout)?,
        Cmd::Setup { shell } => setup(shell)?,
        Cmd::Init {
            shell: Shell::Zsh | Shell::Bash,
        } => {
            print!("{}", shell::HOOK);
            // Leave the tab alone if an account was already chosen for it.
            let chosen = ["CCTABS_ACCOUNT", "CLAUDE_CONFIG_DIR"]
                .iter()
                .any(|v| std::env::var_os(v).is_some());
            if !chosen {
                // A problem here must not break the user's shell startup.
                match startup_exports(&store) {
                    Ok(text) => print!("{text}"),
                    Err(e) => eprintln!("cctabs: {e:#}"),
                }
            }
        }
    }
    Ok(())
}

fn setup(shell: Option<Shell>) -> Result<()> {
    let name = match shell {
        Some(Shell::Zsh) => "zsh",
        Some(Shell::Bash) => "bash",
        None => shell::detect()?,
    };
    let path = shell::startup_file(name)?;
    if shell::install(name, &path)? {
        println!(
            "Added cctabs to {}. Open a new tab to use it.",
            path.display()
        );
    } else {
        println!("{} already loads cctabs.", path.display());
    }
    Ok(())
}

fn startup_exports(store: &Store) -> Result<String> {
    let name = store.default_account()?;
    if name == DEFAULT {
        return Ok(String::new());
    }
    shell::exports(&name, store.dir(&name)?.as_deref())
}

fn login(store: &Store, name: &str) -> Result<()> {
    let dir = store.dir(name)?;
    println!("Signing in to '{name}'. Check that your browser shows the right Claude account.");
    if !claude::auth(name, dir.as_deref(), "login")? {
        bail!("sign-in didn't finish. Try again with `cctabs login {name}`");
    }
    println!("Done. Use it in this tab with: cctabs use {name}");
    Ok(())
}

fn list(store: &Store) -> Result<()> {
    let current = store.current()?;
    let default = store.default_account()?;
    for name in store.names()? {
        let mark = if current.as_deref() == Some(name.as_str()) {
            '*'
        } else {
            ' '
        };
        let mut notes = Vec::new();
        if name == DEFAULT {
            notes.push("your original ~/.claude login");
        }
        if name == default {
            notes.push("new tabs start here");
        }
        let line = format!("{mark} {name:<16} {}", notes.join(", "));
        println!("{}", line.trim_end());
    }
    if current.is_none() {
        println!("\nThis tab uses a CLAUDE_CONFIG_DIR that cctabs doesn't manage.");
    }
    Ok(())
}

fn show_usage(store: &Store, name: Option<String>, days: u16) -> Result<()> {
    let one = name.is_some();
    let names = match name {
        Some(name) => vec![name],
        None => store.names()?,
    };
    let today = chrono::Local::now().date_naive();
    let since = today - chrono::Days::new(u64::from(days) - 1);

    let mut dirs = Vec::new();
    for name in names {
        dirs.push((store.dir(&name)?, store.config_dir(&name)?, name));
    }
    // Ask for every account's limits at once, while reading the logs here.
    let (limits, days) = std::thread::scope(|s| {
        let asking: Vec<_> = dirs
            .iter()
            .map(|(dir, config, name)| {
                s.spawn(move || {
                    claude::usage(name, dir.as_deref(), config)
                        .and_then(|json| limits::parse(&json))
                })
            })
            .collect();
        let days: Vec<_> = dirs
            .iter()
            .map(|(_, config, _)| usage::read(config, since))
            .collect();
        let limits: Vec<_> = asking
            .into_iter()
            .map(|t| {
                t.join()
                    .unwrap_or_else(|_| Err("unexpected error".to_owned()))
            })
            .collect();
        (limits, days)
    });
    let names = || dirs.iter().map(|(_, _, name)| name.clone());
    let limits: Vec<_> = names().zip(limits).collect();
    println!(
        "Plan limits, as last reported to Claude Code\n\n{}",
        limits::table(&limits)
    );

    let mut accounts = Vec::new();
    let mut by_day = usage::Days::new();
    let mut all = usage::Total::default();
    for (name, days) in names().zip(days) {
        let mut total = usage::Total::default();
        for (day, t) in days? {
            total.add(&t);
            by_day.entry(day).or_default().add(&t);
        }
        all.add(&total);
        accounts.push((name, total));
    }

    let who = if one { &accounts[0].0 } else { "all accounts" };
    println!("Tokens used by {who}, {since} to {today}\n");
    if by_day.is_empty() {
        println!("No usage found.");
        return Ok(());
    }
    if !one {
        let rows = accounts.iter().map(|(name, t)| (name.clone(), t));
        println!("{}", usage::table("Account", rows));
    }
    let rows = by_day.iter().rev().map(|(day, t)| (day.to_string(), t));
    print!(
        "{}",
        usage::table("Day", rows.chain([("Total".to_owned(), &all)]))
    );
    Ok(())
}

fn remove(store: &Store, name: &str, yes: bool, skip_logout: bool) -> Result<()> {
    if name == DEFAULT {
        bail!("the default account is your original ~/.claude login, so cctabs won't remove it");
    }
    let dir = store.dir(name)?;
    if !yes {
        print!(
            "This signs out of '{name}' and permanently deletes its settings and session history.\n\
             Close any claude sessions using it first. Continue? [y/N] "
        );
        io::stdout().flush()?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer)?;
        if !matches!(answer.trim(), "y" | "Y" | "yes") {
            println!("Nothing was deleted.");
            return Ok(());
        }
    }
    // Sign out first: on macOS the login is in the Keychain, not in the folder.
    if !skip_logout && !claude::auth(name, dir.as_deref(), "logout")? {
        bail!("signing out failed, so nothing was deleted. To delete anyway: `cctabs rm {name} --skip-logout`");
    }
    let was_current = store.current()?.as_deref() == Some(name);
    store.delete(name)?;
    println!("Removed '{name}'.");
    if was_current {
        println!("This tab was using it. Run: cctabs use default");
    }
    Ok(())
}
