# claude-code-tabs

Use a different Claude Code account in every terminal tab, at the same time.

```bash
# Tab 1                    # Tab 2
cctabs use work            cctabs use personal
claude                     claude
```

Unofficial. Not affiliated with or endorsed by Anthropic.

## Install

You need macOS and [Claude Code](https://code.claude.com/docs/en/setup).

```bash
brew install code4mk/tap/cctabs
cctabs setup
```

Then open a new tab. `cctabs setup` adds one line to your `~/.zshrc` (or your
bash startup file), which lets `cctabs use` change the current tab. To add it
yourself instead: `eval "$(cctabs init zsh)"`, or `init bash` for bash.

### Without Homebrew

```bash
curl -fsSL https://raw.githubusercontent.com/code4mk/claude-code-tabs/main/install.sh | sh
```

This checks the download and puts `cctabs` in `~/.local/bin`, without `sudo`.
Then follow the steps it prints. Run it again to update. To choose another
folder, use `| CCTABS_INSTALL_DIR=/some/folder sh`.

### With Rust

If you have [Rust](https://rustup.rs) 1.85 or later:

```bash
cargo install --locked --git https://github.com/code4mk/claude-code-tabs
cctabs setup
```

If a new tab says `cctabs: command not found`, add
`export PATH="$HOME/.cargo/bin:$PATH"` above the cctabs line.

### Uninstall

Remove the `cctabs init` line from your shell's startup file, then run
`brew uninstall cctabs`, `rm ~/.local/bin/cctabs` or
`cargo uninstall claude-code-tabs`, depending on how you installed it. Your accounts stay in `~/.cctabs`. To sign out and
delete one, run `cctabs rm <name>` before uninstalling.

## Use

| Command | What it does |
|---|---|
| `cctabs add work` | Create an account and sign in |
| `cctabs use work` | Use it in this tab |
| `cctabs run work` | Start `claude` once as that account |
| `cctabs run work -- -p "hi"` | The same, with arguments for `claude` |
| `cctabs ls` | List accounts (`*` marks this tab's) |
| `cctabs current` | Show this tab's account |
| `cctabs usage` | Show tokens used by day, for all accounts |
| `cctabs usage work` | The same, for one account |
| `cctabs default work` | Choose the account new tabs start with |
| `cctabs login work` | Sign in again |
| `cctabs rm work` | Sign out and delete its settings and history |

`default` is the login you already had in `~/.claude`. cctabs leaves it as it is,
and `cctabs use default` goes back to it.

When you add an account, check which Claude account your browser is signed in
to. To confirm the account inside Claude Code, run `/status`.

### Usage

`cctabs usage` covers the last 30 days, or as many as you ask for with
`--days 7`. It adds up the session logs Claude Code keeps on this Mac, and sends
nothing anywhere. That means:

- It doesn't include claude.ai, other computers or deleted sessions. Claude Code
  deletes old sessions itself, after 30 days by default.
- It shows tokens, not cost or how much of your plan's limit is left. For those,
  run `/usage` in Claude Code.

## How it works

Each account is a folder in `~/.cctabs/accounts/`. `cctabs use` points
`CLAUDE_CONFIG_DIR` at that folder for the current tab, which is the method
[Claude Code documents](https://code.claude.com/docs/en/authentication#log-in-with-multiple-accounts)
for multiple accounts. Claude Code does the sign-in and stores the login itself.
cctabs never reads or copies it.

## Good to know

- A running `claude` session keeps its account. `cctabs use` affects the next one.
- Each account has its own settings, `CLAUDE.md`, skills and history.
- Don't rename or move `~/.cctabs`. On macOS the login is tied to the folder's
  path, so you would have to sign in again.
- Variables such as `ANTHROPIC_API_KEY` override an account's login.
  `cctabs use` warns about them and `cctabs run` ignores them.
- Claude Console sign-ins without an API key are stored outside these folders,
  so cctabs can't keep two of those apart.
- If `claude` isn't on your `PATH`, set `CCTABS_CLAUDE` to its full path for
  `add`, `login`, `run` and `rm`.

## Develop

```bash
cargo test
```

The tests use a fake `claude` and a temporary home folder.

To release, set the version in `Cargo.toml`, run `cargo check` to update
`Cargo.lock`, commit, then push a matching tag such as `v0.1.0`. GitHub Actions
builds the binaries and updates the Homebrew tap.

## License

[MIT](LICENSE)
