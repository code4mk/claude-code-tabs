//! End-to-end tests with a fake `claude`, so they never touch a real login.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_cctabs");

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        // The space and quote check that paths are quoted correctly.
        let dir = std::env::temp_dir().join(format!("cctabs it's {} {id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        let fake = dir.join("bin/claude");
        fs::write(
            &fake,
            "#!/bin/sh\n\
             if [ \"$2\" = /usage ]; then\n\
               case \"${CLAUDE_CONFIG_DIR-}\" in\n\
                 */work) echo '{\"result\":\"Current session: 4% used · 56m of 5h · resets Jan 1 at 8am (Asia/Dhaka)\"}' ;;\n\
                 */idle) echo '{\"is_error\":true,\"result\":\"Not logged in\"}'; exit 1 ;;\n\
               esac\n\
               exit\n\
             fi\n\
             echo \"dir=${CLAUDE_CONFIG_DIR-unset} key=${ANTHROPIC_API_KEY-unset} args=$*\"\n\
             [ \"$2\" != logout ] || [ -z \"$FAIL_LOGOUT\" ]\n",
        )
        .unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
        Self(dir)
    }

    fn command(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        let bin_dir = Path::new(BIN).parent().unwrap();
        cmd.env_clear().env("HOME", &self.0).env(
            "PATH",
            format!(
                "{}:{}:/usr/bin:/bin",
                self.0.join("bin").display(),
                bin_dir.display()
            ),
        );
        cmd
    }

    fn cctabs(&self, args: &[&str]) -> Output {
        self.command(BIN).args(args).output().unwrap()
    }

    fn account(&self, name: &str) -> PathBuf {
        self.0.join(".cctabs/accounts").join(name)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn add_signs_in_with_the_accounts_own_folder() {
    let s = Sandbox::new();
    let o = s.cctabs(&["add", "work"]);
    assert!(o.status.success(), "{}", err(&o));
    let want = format!(
        "dir={} key=unset args=auth login",
        s.account("work").display()
    );
    assert!(out(&o).contains(&want), "{}", out(&o));
    let mode = fs::metadata(s.account("work"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
    assert!(!s.cctabs(&["add", "work"]).status.success());
    assert!(!s.cctabs(&["add", "../evil"]).status.success());
    assert!(!s.cctabs(&["add", "default"]).status.success());
}

#[test]
fn run_passes_arguments_and_drops_api_keys() {
    let s = Sandbox::new();
    s.cctabs(&["add", "work", "--no-login"]);
    let run = |args: &[&str]| {
        let o = s
            .command(BIN)
            .env("ANTHROPIC_API_KEY", "k")
            .args(args)
            .output()
            .unwrap();
        out(&o)
    };
    let dir = s.account("work");
    let dir = dir.display();
    assert_eq!(
        run(&["run", "work", "-p", "hi"]),
        format!("dir={dir} key=unset args=-p hi\n")
    );
    assert_eq!(
        run(&["run", "--keep-env", "work"]),
        format!("dir={dir} key=k args=\n")
    );
    assert_eq!(
        run(&["run", "work", "--", "--help"]),
        format!("dir={dir} key=unset args=--help\n")
    );
    assert_eq!(run(&["run", "default"]), "dir=unset key=k args=\n");
}

#[test]
fn shells_switch_independently() {
    for shell in ["bash", "zsh"] {
        let s = Sandbox::new();
        if s.command(shell).args(["-c", "true"]).output().is_err() {
            eprintln!("{shell} is not installed, skipping");
            continue;
        }
        s.cctabs(&["add", "work", "--no-login"]);
        s.cctabs(&["add", "personal", "--no-login"]);
        let sh = |script: &str| {
            let script = format!("eval \"$(cctabs init {shell})\"\n{script}");
            let o = s.command(shell).args(["-c", &script]).output().unwrap();
            (out(&o), err(&o))
        };

        let (a, e) = sh("cctabs use work; claude");
        assert!(
            a.contains(&format!("dir={} ", s.account("work").display())),
            "{shell}: {a}{e}"
        );
        let (b, _) = sh("cctabs use personal; cctabs current");
        assert_eq!(b, "personal\n", "{shell}");

        // A failed switch reports failure and leaves the tab as it was.
        let (c, _) = sh("cctabs use work; cctabs use nope || echo failed; cctabs current");
        assert_eq!(c, "failed\nwork\n", "{shell}");
        let (d, _) = sh("cctabs use work; cctabs use default; claude");
        assert!(d.starts_with("dir=unset"), "{shell}: {d}");
        let (h, _) = sh("cctabs use --help");
        assert!(h.contains("Usage:"), "{shell}: {h}");

        // New tabs start with the chosen default, but an explicit choice is inherited.
        s.cctabs(&["default", "work"]);
        assert_eq!(sh("cctabs current").0, "work\n", "{shell}");
        let nested = format!(
            "cctabs use default; {shell} -c 'eval \"$(cctabs init {shell})\"; cctabs current'"
        );
        assert_eq!(sh(&nested).0, "default\n", "{shell}");
    }
}

#[test]
fn use_without_the_shell_setup_explains_itself() {
    let s = Sandbox::new();
    s.cctabs(&["add", "work", "--no-login"]);
    let o = s.cctabs(&["use", "work"]);
    assert!(!o.status.success());
    assert!(err(&o).contains("cctabs setup"));
}

#[test]
fn setup_adds_one_line_and_keeps_the_rest() {
    let s = Sandbox::new();
    let setup = |shell: &str| {
        let o = s
            .command(BIN)
            .env("SHELL", shell)
            .arg("setup")
            .output()
            .unwrap();
        (o.status.success(), out(&o))
    };
    let read = |file: &str| fs::read_to_string(s.0.join(file)).unwrap();

    // No newline at the end, and a commented-out line that doesn't count.
    fs::write(s.0.join(".zshrc"), "# cctabs init zsh\nalias a=b").unwrap();
    let want = "# cctabs init zsh\nalias a=b\neval \"$(cctabs init zsh)\"\n";
    assert!(setup("/bin/zsh").0);
    assert_eq!(read(".zshrc"), want);
    assert!(setup("/bin/zsh").1.contains("already"));
    assert_eq!(read(".zshrc"), want);

    // An existing .profile must not be hidden by a new .bash_profile.
    fs::write(s.0.join(".profile"), "").unwrap();
    assert!(setup("/bin/bash").0);
    assert_eq!(read(".profile"), "eval \"$(cctabs init bash)\"\n");
    assert!(!s.0.join(".bash_profile").exists());

    assert!(!setup("/usr/bin/fish").0);
}

#[test]
fn usage_counts_each_reply_once() {
    let s = Sandbox::new();
    s.cctabs(&["add", "work", "--no-login"]);
    s.cctabs(&["add", "idle", "--no-login"]);
    let now = s
        .command("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%S.000Z"])
        .output()
        .unwrap();
    let now = out(&now).trim().to_owned();
    let line = |id: &str, time: &str, output: u32| {
        format!(
            r#"{{"type":"assistant","timestamp":"{time}","sessionId":"s{id}","requestId":"r{id}","message":{{"id":"m{id}","usage":{{"input_tokens":3,"output_tokens":{output},"cache_read_input_tokens":2000}}}}}}"#
        )
    };
    let log = |dir: PathBuf, lines: &[String]| {
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("log.jsonl"), lines.join("\n")).unwrap();
    };
    log(
        s.account("work").join("projects/p"),
        &[
            r#"{"type":"user","message":"hi"}"#.to_owned(),
            line("1", &now, 10),
            line("1", &now, 40),
            line("2", "2020-01-01T00:00:00.000Z", 500),
            r#"{"type":"assistant","timest"#.to_owned(),
        ],
    );
    // A resumed session repeats the reply; a subagent's log is in a subfolder.
    log(
        s.account("work").join("projects/p/s1/subagents"),
        &[line("1", &now, 40), line("3", &now, 5)],
    );
    log(s.0.join(".claude/projects/p"), &[line("4", &now, 100)]);

    let row = |args: &[&str], label: &str| {
        let o = s.cctabs(args);
        assert!(o.status.success(), "{}", err(&o));
        let text = out(&o);
        let row = text.lines().rfind(|l| l.starts_with(label));
        row.map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    let all = |label| row(&["usage"], label).unwrap();
    assert_eq!(all("work"), "work 2 6 45 0 4.0K");
    assert_eq!(all("default"), "default 1 3 100 0 2.0K");
    assert_eq!(all("idle"), "idle 0 0 0 0 0");
    assert_eq!(all("Total"), "Total 3 9 145 0 6.0K");

    // The limits come first. One account's failure doesn't hide the rest.
    let text = out(&s.cctabs(&["usage"]));
    let squeezed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(squeezed.contains("work session 4% Jan 1 at 8am"), "{text}");
    assert!(
        squeezed.contains("idle not available: Not logged in"),
        "{text}"
    );
    assert!(squeezed.contains("default not available:"), "{text}");
    let o = s
        .command(BIN)
        .env("CCTABS_CLAUDE", "/nope")
        .args(["usage", "work"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("could not find `claude`"), "{}", out(&o));

    let one = ["usage", "work"];
    assert_eq!(row(&one, "Total").unwrap(), "Total 2 6 45 0 4.0K");
    assert_eq!(row(&one, "default"), None);
    let long = ["usage", "work", "--days", "3650"];
    assert_eq!(row(&long, "Total").unwrap(), "Total 3 9 545 0 6.0K");
    assert!(row(&["usage", "idle"], "No usage found").is_some());
    assert!(!s.cctabs(&["usage", "nope"]).status.success());
    assert!(!s.cctabs(&["usage", "--days", "0"]).status.success());
}

#[test]
fn a_broken_config_does_not_break_shell_startup() {
    let s = Sandbox::new();
    fs::create_dir_all(s.0.join(".cctabs")).unwrap();
    fs::write(s.0.join(".cctabs/config.toml"), "not toml [").unwrap();
    let o = s.cctabs(&["init", "zsh"]);
    assert!(o.status.success());
    assert!(out(&o).contains("cctabs()"));
}

#[test]
fn rm_asks_signs_out_and_resets_the_default() {
    let s = Sandbox::new();
    s.cctabs(&["add", "work", "--no-login"]);
    s.cctabs(&["default", "work"]);

    // No answer means no.
    assert!(out(&s.cctabs(&["rm", "work"])).contains("Nothing was deleted"));
    assert!(s.account("work").exists());

    let o = s
        .command(BIN)
        .env("FAIL_LOGOUT", "1")
        .args(["rm", "work", "-y"])
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert!(s.account("work").exists());

    let o = s.cctabs(&["rm", "work", "-y"]);
    assert!(out(&o).contains("args=auth logout"), "{}", err(&o));
    assert!(!s.account("work").exists());
    assert_eq!(out(&s.cctabs(&["default"])), "default\n");
    assert!(!s.cctabs(&["rm", "default", "-y"]).status.success());
}
