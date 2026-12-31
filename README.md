# claude-code-tabs

Use a different Claude Code account in every terminal tab, at the same time.

```bash
# Tab 1                    # Tab 2
cctabs use work            cctabs use personal
claude                     claude
```

Unofficial. Not affiliated with or endorsed by Anthropic.

## Install

You need macOS, [Rust](https://rustup.rs) 1.85 or later, and
[Claude Code](https://code.claude.com/docs/en/setup). From this folder:

```bash
cargo install --path .
```

Then load the shell setup, which lets `cctabs use` change the current tab.

zsh:

```bash
echo 'eval "$(cctabs init zsh)"' >> ~/.zshrc
```

bash:

```bash
echo 'eval "$(cctabs init bash)"' >> ~/.bash_profile
```

Open a new tab. If it says `cctabs: command not found`, add
`export PATH="$HOME/.cargo/bin:$PATH"` above that line.

## Use

| Command | What it does |
|---|---|
| `cctabs add work` | Create an account and sign in |
| `cctabs use work` | Use it in this tab |
| `cctabs run work` | Start `claude` once as that account |
| `cctabs run work -- -p "hi"` | The same, with arguments for `claude` |
| `cctabs ls` | List accounts (`*` marks this tab's) |
| `cctabs current` | Show this tab's account |
| `cctabs default work` | Choose the account new tabs start with |
| `cctabs login work` | Sign in again |
| `cctabs rm work` | Sign out and delete its settings and history |

`default` is the login you already had in `~/.claude`. cctabs leaves it as it is,
and `cctabs use default` goes back to it.

When you add an account, check which Claude account your browser is signed in
to. To confirm the account inside Claude Code, run `/status`.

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
