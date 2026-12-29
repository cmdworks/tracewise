//! Linked git worktrees: each checkout has its own copy of every file, so each has its own history, locks and notices.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

struct Repo {
    _t: tempfile::TempDir,
    home: PathBuf,
    main: PathBuf,
    wt: PathBuf,
}

fn command(program: &str, dir: &Path, home: &Path) -> Command {
    let mut c = Command::new(program);
    c.current_dir(dir).env("HOME", home).env("TRACEWISE_HOME", home).env("GIT_CONFIG_GLOBAL", "/dev/null");
    for (k, v) in [("GIT_AUTHOR_NAME", "e"), ("GIT_AUTHOR_EMAIL", "e@e"), ("GIT_COMMITTER_NAME", "e"), ("GIT_COMMITTER_EMAIL", "e@e")] {
        c.env(k, v);
    }
    c
}

fn git(dir: &Path, home: &Path, args: &[&str]) {
    let out = command("git", dir, home).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

impl Repo {
    fn new() -> Self {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap();
        let (home, main, wt) = (root.join("home"), root.join("main"), root.join("wt"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&main).unwrap();
        let r = Repo { _t: t, home, main, wt };
        git(&r.main, &r.home, &["init", "-q", "-b", "main"]);
        std::fs::write(r.main.join("a.txt"), "one\n").unwrap();
        std::fs::write(r.main.join(".tracewiseconfig"), "[profile]\ncoordination = true\n").unwrap();
        git(&r.main, &r.home, &["add", "-A"]);
        git(&r.main, &r.home, &["commit", "-qm", "one"]);
        r.tw(&r.main, &["init", "--agents", "none"]);
        r.add_worktree();
        r
    }

    fn add_worktree(&self) {
        git(&self.main, &self.home, &["worktree", "add", "-q", "--detach", self.wt.to_str().unwrap()]);
    }

    fn tw(&self, dir: &Path, args: &[&str]) -> String {
        let out = command(env!("CARGO_BIN_EXE_tracewise"), dir, &self.home).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    }

    /// Paths of the recorded changes, the baseline left out.
    fn changes(&self, dir: &Path) -> Vec<String> {
        let log: serde_json::Value = serde_json::from_str(&self.tw(dir, &["log", "--json"])).unwrap();
        let rows = log.as_array().unwrap().iter().filter(|c| c["op"] != "baseline");
        rows.map(|c| c["path"].as_str().unwrap().to_string()).collect()
    }

    fn hook(&self, dir: &Path, event: &str, agent: &str, session: &str) -> serde_json::Value {
        let mut child = command(env!("CARGO_BIN_EXE_tracewise"), dir, &self.home)
            .args(["hook", event])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = serde_json::json!({"agent": agent, "session": session, "paths": ["a.txt"]});
        child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
        serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap()
    }
}

#[test]
fn an_edit_in_a_worktree_is_recorded_once_and_switching_checkouts_records_nothing() {
    let r = Repo::new();
    r.tw(&r.wt, &["scan"]); // the first command starts the worktree's history
    std::fs::write(r.wt.join("a.txt"), "from the worktree\n").unwrap();
    for _ in 0..2 {
        r.tw(&r.wt, &["scan"]);
        r.tw(&r.main, &["scan"]);
    }
    assert_eq!(r.changes(&r.wt), ["a.txt"], "one edit, one record");
    assert!(r.changes(&r.main).is_empty(), "nobody edited the main checkout");
    let id = |d: &Path| serde_json::from_str::<serde_json::Value>(&r.tw(d, &["status", "--json"])).unwrap()["repo_id"].clone();
    assert_eq!(id(&r.wt), id(&r.main), "still one project");
}

#[test]
fn locks_hold_inside_a_checkout_and_not_across() {
    let r = Repo::new();
    r.tw(&r.wt, &["scan"]);
    assert_eq!(r.hook(&r.wt, "pre-edit", "codex", "s1")["decision"], "allow");
    assert_eq!(r.hook(&r.main, "pre-edit", "claude", "s2")["decision"], "allow", "another copy of the file");
    let denied = r.hook(&r.wt, "pre-edit", "claude", "s3");
    assert_eq!(denied["decision"], "deny", "the same copy: {denied}");
}

#[test]
fn a_hook_starts_a_new_worktrees_history_and_a_recreated_worktree_starts_afresh() {
    let r = Repo::new();
    r.hook(&r.wt, "prompt", "claude", "s1");
    let db_of = |r: &Repo| tracewise_git::RepoPaths::discover(&r.wt).unwrap().data_dir_in(&r.home).join("tracewise.db");
    let t = Instant::now();
    while !db_of(&r).is_file() {
        assert!(t.elapsed() < Duration::from_secs(20), "the hook started no history");
        std::thread::sleep(Duration::from_millis(50));
    }
    let first = db_of(&r);
    git(&r.main, &r.home, &["worktree", "remove", "--force", r.wt.to_str().unwrap()]);
    std::fs::write(r.main.join("a.txt"), "two\n").unwrap();
    git(&r.main, &r.home, &["commit", "-qam", "two"]);
    r.add_worktree();
    assert!(r.changes(&r.wt).is_empty(), "no history of the removed worktree, no edit nobody made");
    assert_ne!(db_of(&r), first);
}
