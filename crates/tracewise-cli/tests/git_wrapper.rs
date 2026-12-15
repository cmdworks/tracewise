//! The git wrapper records what a git command changed, also when git is called with options before the command (`git -C dir ...`).
mod common;
use common::Repo;
use std::process::Command;

fn plain_git(repo: &Repo, args: &[&str]) {
    let out = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(repo.dir()).output().unwrap();
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn checkout_through_dash_c_is_recorded_like_a_plain_checkout() {
    let repo = Repo::new("");
    repo.write("a.txt", "one\n");
    plain_git(&repo, &["add", "-A"]);
    plain_git(&repo, &["commit", "-q", "-m", "one"]);
    // git's default branch name differs between machines
    plain_git(&repo, &["branch", "-M", "main"]);
    plain_git(&repo, &["checkout", "-q", "-b", "other"]);
    repo.write("a.txt", "two\n");
    assert!(repo.with("human:me", &["scan"], None, &[]).ok());
    plain_git(&repo, &["commit", "-q", "-am", "two"]);

    let dir = repo.dir().to_str().unwrap().to_string();
    let run = repo.as_program("git", &["-C", &dir, "checkout", "-q", "main"], &[]);
    assert!(run.ok(), "{}", run.err);
    assert_eq!(repo.read("a.txt"), "one\n");

    let log = repo.with("human:me", &["log", "--json"], None, &[]).json();
    let from_git = log.as_array().unwrap().iter().any(|c| c["path"] == "a.txt" && c["source"] == "git");
    assert!(from_git, "the checkout made through `git -C` is recorded as a git change: {log}");
}
