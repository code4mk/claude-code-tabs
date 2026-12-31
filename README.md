# cctabs

**Use a different Claude Code account in every terminal tab, at the same time.**

[![Release](https://img.shields.io/github/v/release/code4mk/claude-code-tabs)](https://github.com/code4mk/claude-code-tabs/releases/latest)
[![License: MIT](https://img.shields.io/github/license/code4mk/claude-code-tabs)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)

```bash
# Tab 1                    # Tab 2
cctabs use work            cctabs use personal
claude                     claude
```

Claude Code keeps one login at a time, so moving between a work and a personal
account usually means signing out and back in. cctabs gives each account its own
login, settings and history, and lets each tab choose one.

> [!NOTE]
> cctabs is a community project. It is not affiliated with or endorsed by
> Anthropic.

## Highlights

- **Accounts side by side.** Each tab has its own account, and switching one tab
  doesn't affect the others.
- **Usage in one place.** See the plan limits and daily tokens of every account
  with `cctabs usage`.
- **Your login stays with Claude Code.** Claude Code does the sign-in and stores
  it. cctabs never reads or copies it.
- **Your current setup stays as it is.** Your existing login is still there as
  `default`.
- **Small and simple.** One program and one line in your shell's startup file.

## Quick start

You need macOS and [Claude Code](https://code.claude.com/docs/en/setup).

**1. Install**

```bash
brew install code4mk/tap/cctabs
cctabs setup
```

**2. Open a new tab and add an account**

```bash
cctabs add work
```

This opens your browser to sign in. Check that the browser is using the account
you want to add.

**3. Use it**

```bash
cctabs use work
claude
```

To confirm the account inside Claude Code, run `/status`.

## Commands

| Command | What it does |
|---|---|
| `cctabs add work` | Create an account and sign in |
| `cctabs use work` | Use it in this tab |
| `cctabs run work` | Start `claude` once as that account |
| `cctabs run work -- -p "hi"` | The same, with arguments for `claude` |
| `cctabs ls` | List accounts (`*` marks this tab's) |
| `cctabs current` | Show this tab's account |
| `cctabs usage` | Show plan limits and tokens by day, for all accounts |
| `cctabs usage work` | The same, for one account |
| `cctabs default work` | Choose the account new tabs start with |
| `cctabs login work` | Sign in again |
| `cctabs rm work` | Sign out and delete its settings and history |

To go back to the login you had before cctabs, run `cctabs use default`.

## Usage and limits

```console
$ cctabs usage --days 2
Plan limits, as last reported to Claude Code

Account          Limit                 Used  Resets
default          session                12%  Jan 1 at 8am
default          week (all models)      34%  Jan 3 at 1pm
work             session                 5%  Jan 1 at 9am
work             week (all models)      19%  Jan 4 at 4am

Tokens used by all accounts, 2026-12-31 to 2027-01-01

Account          Sessions    Input   Output Cache write Cache read
default                 3     1.2K   310.4K      702.5K      48.1M
work                    2      840   152.8K      350.9K      26.4M

Day              Sessions    Input   Output Cache write Cache read
2027-01-01              2      900   198.0K      420.6K      31.2M
2026-12-31              3     1.1K   265.2K      632.8K      43.3M
Total                   5     2.0K   463.2K        1.1M      74.5M
```

| | Plan limits | Tokens by day |
|---|---|---|
| **Source** | Claude Code's own `/usage` command | Session logs on this Mac |
| **claude.ai and other computers** | Included | Not included |
| **Without internet** | Shows the last limits Claude Code saw | Works |

Checking the limits uses no tokens. The token history covers the last 30 days,
or as many as you ask for with `--days`. Claude Code deletes old sessions itself,
after 30 days by default, and those are no longer counted.

If two accounts show the same limits, they are probably signed in to the same
Claude account.

## How it works

Each account is a folder in `~/.cctabs/accounts/`. `cctabs use` points
`CLAUDE_CONFIG_DIR` at that folder for the current tab, which is the method
[Claude Code documents](https://code.claude.com/docs/en/authentication#log-in-with-multiple-accounts)
for multiple accounts.

cctabs itself makes no network requests. It runs `claude` for signing in, signing
out and checking plan limits.

## Good to know

- **Running sessions keep their account.** `cctabs use` affects the next `claude`
  you start.
- **Accounts share nothing.** Each has its own settings, `CLAUDE.md`, skills and
  history.
- **Don't rename or move `~/.cctabs`.** On macOS the login is tied to the folder's
  path, so you would have to sign in again.
- **API keys take priority.** Variables such as `ANTHROPIC_API_KEY` override an
  account's login. `cctabs use` warns about them and `cctabs run` ignores them.
- **Claude Console accounts are limited.** Console sign-ins without an API key are
  stored outside these folders, so cctabs can't keep two of those apart.

## Other ways to install

<details>
<summary><b>Without Homebrew</b></summary>

```bash
curl -fsSL https://raw.githubusercontent.com/code4mk/claude-code-tabs/main/install.sh | sh
```

This checks the download and puts `cctabs` in `~/.local/bin`, without `sudo`.
Then follow the steps it prints. To choose another folder, use
`| CCTABS_INSTALL_DIR=/some/folder sh`.

</details>

<details>
<summary><b>With Rust 1.85 or later</b></summary>

```bash
cargo install --locked --git https://github.com/code4mk/claude-code-tabs
cctabs setup
```

</details>

<details>
<summary><b>Set up the shell yourself</b></summary>

`cctabs setup` adds one line to your shell's startup file. To add it yourself, put
this in `~/.zshrc`:

```bash
eval "$(cctabs init zsh)"
```

For bash, use `init bash` in `~/.bash_profile`.

</details>

## Update

| Installed with | Update with |
|---|---|
| Homebrew | `brew update && brew upgrade cctabs` |
| curl or Rust | Run the install command again |

## Uninstall

1. To sign out of an account and delete it, run `cctabs rm <name>`. Accounts you
   don't remove stay in `~/.cctabs`.
2. Remove the `cctabs init` line from your shell's startup file.
3. Run `brew uninstall cctabs`, `rm ~/.local/bin/cctabs` or
   `cargo uninstall claude-code-tabs`, depending on how you installed it.

## Troubleshooting

| Problem | Fix |
|---|---|
| `cctabs: command not found` in a new tab | Put the folder `cctabs` is in on your `PATH`, above the `cctabs init` line. For Rust: `export PATH="$HOME/.cargo/bin:$PATH"` |
| `the shell setup isn't loaded in this tab` | Run `cctabs setup`, then open a new tab |
| `could not find claude` | Install Claude Code, or set `CCTABS_CLAUDE` to its full path |
| The wrong account is signed in | Switch accounts in your browser, then run `cctabs login <name>` |

## Contributing

Bug reports, ideas and pull requests are welcome in
[Issues](https://github.com/code4mk/claude-code-tabs/issues). For a bug, please
include your macOS version and the output of `cctabs --version`.

```bash
git clone https://github.com/code4mk/claude-code-tabs.git
cd claude-code-tabs
cargo test
```

The tests use a fake `claude` and a temporary home folder, so they never touch
your real accounts.

<details>
<summary><b>Releasing a new version</b></summary>

1. Set the version in `Cargo.toml` and run `cargo check` to update `Cargo.lock`.
2. Commit and push to `main`.
3. Push a matching tag separately, such as `git tag v0.2.0 && git push origin v0.2.0`.

GitHub Actions then tests, builds and publishes the release, and updates the
Homebrew tap.

</details>

## License

[MIT](LICENSE)
