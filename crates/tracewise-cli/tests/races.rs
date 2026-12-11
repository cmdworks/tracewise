//! Several Tracewise processes at once against one project: an editor reporting saves (`record`), commands that read the history
//! (and so run the catch-up scan first), and an agent reporting through MCP. Whatever order they land in, every version of a file
//! is recorded exactly once, the history stays verifiable, and a change an agent declared is not left as the person's.
mod common;
use common::Repo;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::thread;

fn changes_of(repo: &Repo, path: &str) -> Vec<Value> {
    repo.rows(&[]).into_iter().filter(|r| r["path"] == path && r["op"] != "baseline").collect()
}

fn assert_verifies(repo: &Repo) {
    let run = repo.me(&["doctor", "--verify"]);
    assert!(run.ok() && run.out.starts_with("ok"), "the history does not verify:\n{}\n{}", run.out, run.err);
}

/// Runs each command in its own thread at the same moment; returns (args, exit code, stderr) for those that failed.
fn all_at_once(repo: &Repo, commands: &[&[&str]]) -> Vec<(String, i32, String)> {
    let barrier = std::sync::Barrier::new(commands.len());
    thread::scope(|s| {
        let handles: Vec<_> = commands
            .iter()
            .map(|args| {
                let barrier = &barrier;
                s.spawn(move || {
                    barrier.wait();
                    let run = repo.me(args);
                    (args.join(" "), run.code, run.err)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).filter(|(_, code, _)| *code != 0).collect()
    })
}

#[test]
fn a_save_reported_while_history_is_being_read_is_recorded_once() {
    let repo = Repo::new("");
    let versions = 12;
    for i in 1..=versions {
        repo.later();
        repo.write("a.txt", &format!("version {i}\n"));
        let failed = all_at_once(&repo, &[&["record", "--source", "vscode", "a.txt"], &["log"], &["blame", "a.txt"], &["log", "--json"]]);
        assert!(failed.is_empty(), "version {i}: {failed:?}");
    }
    let changes = changes_of(&repo, "a.txt");
    assert_eq!(changes.len(), versions, "each version once, never twice and never lost: {changes:#?}");
    assert!(changes.iter().all(|c| c["actor"]["kind"] == "human"), "{changes:#?}");
    assert_verifies(&repo);
}

#[test]
fn many_files_saved_at_once_each_get_exactly_one_change() {
    let repo = Repo::new("");
    let files: Vec<String> = (0..10).map(|i| format!("f{i}.txt")).collect();
    for f in &files {
        repo.write(f, &format!("{f} written\n"));
    }
    let mut commands: Vec<Vec<&str>> = files.iter().map(|f| vec!["record", f.as_str()]).collect();
    commands.extend([vec!["log"], vec!["log"], vec!["scan"]]);
    let refs: Vec<&[&str]> = commands.iter().map(Vec::as_slice).collect();
    let failed = all_at_once(&repo, &refs);
    assert!(failed.is_empty(), "{failed:?}");
    for f in &files {
        assert_eq!(changes_of(&repo, f).len(), 1, "{f}");
    }
    assert_verifies(&repo);
}

#[test]
fn an_agent_edit_stays_the_agents_when_the_editor_and_a_reader_get_there_first() {
    let repo = Repo::uninitialised("");
    repo.write("a.txt", "one\n");
    assert!(repo.me(&["init"]).ok());
    let mut child = Command::new(env!("CARGO_BIN_EXE_tracewise"))
        .args(["mcp", "--agent", "cline"])
        .current_dir(repo.dir())
        .env("TRACEWISE_HOME", repo.home())
        .env("HOME", repo.home())
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("TRACEWISE_ACTOR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut call = |id: u64, tool: &str, args: Value| -> Value {
        writeln!(stdin, "{}", json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": tool, "arguments": args } }))
            .unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };
    let before = call(1, "before_edit", json!({ "files": ["a.txt"], "why": "split a.txt into two parts" }));
    assert_ne!(before["result"]["isError"], true, "{before}");
    repo.write("a.txt", "one\ntwo\n");
    // the editor reports the save and two readers catch up, all before the agent says it is done
    let failed = all_at_once(&repo, &[&["record", "--source", "vscode", "a.txt"], &["log"], &["blame", "a.txt"]]);
    assert!(failed.is_empty(), "{failed:?}");
    let after = call(2, "after_edit", json!({ "files": ["a.txt"] }));
    assert_ne!(after["result"]["isError"], true, "{after}");
    drop(stdin);
    let _ = child.wait();
    let changes = changes_of(&repo, "a.txt");
    assert_eq!(changes.len(), 1, "one change, not one per process that saw it: {changes:#?}");
    assert_eq!(changes[0]["actor"]["name"], "cline", "{:#}", changes[0]);
    assert_eq!(changes[0]["why"], "split a.txt into two parts");
    assert_verifies(&repo);
}
