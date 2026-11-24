//! `tracewise mcp`: an agent that lives in an editor and has no hooks reports its edits through MCP, and what is recorded is
//! what a hook would have recorded: the agent's name, exact, with the reason it gave.
mod common;
use common::Repo;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Client {
    child: Child,
    stdin: ChildStdin,
    out: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start(repo: &Repo, args: &[&str]) -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tracewise"))
            .arg("mcp")
            .args(args)
            .current_dir(repo.dir())
            .env("TRACEWISE_HOME", repo.home())
            .env("HOME", repo.home())
            .env_remove("CLAUDECODE")
            .env_remove("TRACEWISE_ACTOR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        Client { child, stdin, out, next: 1 }
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        writeln!(self.stdin, "{}", json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).unwrap();
        self.stdin.flush().unwrap();
        let mut line = String::new();
        self.out.read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert_eq!(v["id"], id);
        v
    }

    fn call(&mut self, tool: &str, args: Value) -> (bool, String) {
        let v = self.request("tools/call", json!({ "name": tool, "arguments": args }));
        (v["result"]["isError"] == true, v["result"]["content"][0]["text"].as_str().unwrap_or("").to_string())
    }

    fn finish(mut self) {
        drop(self.stdin);
        let _ = self.child.wait();
    }
}

fn repo() -> Repo {
    let repo = Repo::uninitialised("");
    repo.write("a.txt", "one\n");
    repo.write("b.txt", "two\n");
    assert!(repo.me(&["init"]).ok());
    repo
}

#[test]
fn the_edit_tools_record_the_agents_change_as_the_agents_with_its_reason() {
    let repo = repo();
    let mut mcp = Client::start(&repo, &["--agent", "cline"]);
    let init = mcp.request("initialize", json!({ "protocolVersion": "2025-03-26", "clientInfo": { "name": "whatever" } }));
    assert_eq!(init["result"]["serverInfo"]["name"], "tracewise");
    assert_eq!(mcp.request("tools/list", json!({}))["result"]["tools"].as_array().unwrap().len(), 5);

    let (err, text) = mcp.call("before_edit", json!({ "files": ["a.txt"], "why": "rename the helper in a.txt" }));
    assert!(!err, "{text}");
    repo.write("a.txt", "one\nrenamed\n");
    let (err, text) = mcp.call("after_edit", json!({ "files": ["a.txt"] }));
    assert!(!err, "{text}");
    mcp.finish();

    let rows = repo.rows(&[]);
    let row = rows.iter().find(|r| r["path"] == "a.txt" && r["op"] != "baseline").expect("a change for a.txt");
    assert_eq!((row["actor"]["kind"].as_str(), row["actor"]["name"].as_str()), (Some("agent"), Some("cline")), "{row}");
    assert_eq!(row["confidence"], "exact");
    assert_eq!(row["why"], "rename the helper in a.txt");
}

#[test]
fn the_read_tools_answer_in_a_few_lines() {
    let repo = repo();
    let mut mcp = Client::start(&repo, &["--agent", "cline"]);
    mcp.request("initialize", json!({}));
    mcp.call("before_edit", json!({ "files": ["a.txt"], "why": "add the second line to a.txt" }));
    repo.write("a.txt", "one\nsecond\n");
    mcp.call("after_edit", json!({ "files": ["a.txt"] }));

    let (err, blame) = mcp.call("blame", json!({ "path": "a.txt" }));
    assert!(!err && blame.starts_with("L2 cline") && blame.contains("add the second line to a.txt"), "{blame}");
    assert_eq!(blame.lines().count(), 1, "the line from before Tracewise is left out");
    let (err, log) = mcp.call("log", json!({ "limit": 5 }));
    assert!(!err && log.starts_with("#1 modify a.txt cline"), "{log}");
    let (err, why) = mcp.call("why", json!({ "path": "a.txt", "line": 2 }));
    assert!(!err && why.contains("cline") && why.contains("add the second line"), "{why}");
    let (err, nothing) = mcp.call("log", json!({ "path": "b.txt" }));
    assert!(!err && nothing.contains("no changes"), "{nothing}");
    mcp.finish();
}

#[test]
fn a_save_an_editor_reports_while_the_agent_works_is_not_recorded_as_the_persons() {
    let repo = repo();
    let mut mcp = Client::start(&repo, &["--agent", "windsurf"]);
    mcp.request("initialize", json!({}));
    let (err, text) = mcp.call("before_edit", json!({ "files": ["a.txt"], "why": "tidy a.txt before the release" }));
    assert!(!err, "{text}");
    repo.write("a.txt", "one\ntidied\n");
    // the editor's extension reports the save before the agent says it is done
    let rec = repo.me(&["record", "--source", "vscode", "a.txt", "--json"]);
    assert!(rec.ok(), "{}", rec.err);
    mcp.call("after_edit", json!({ "files": ["a.txt"] }));
    mcp.finish();
    let row = repo.rows(&[]).into_iter().find(|r| r["path"] == "a.txt" && r["op"] != "baseline").unwrap();
    assert_ne!(row["actor"]["kind"], "human", "an open agent window makes it the agent's or unclear, not the person's: {row}");
}

#[test]
fn a_refused_or_bad_call_is_an_error_the_agent_can_read() {
    let repo = repo();
    let mut mcp = Client::start(&repo, &["--agent", "cline"]);
    mcp.request("initialize", json!({}));
    let (err, text) = mcp.call("before_edit", json!({ "files": ["a.txt"] }));
    assert!(err && text.contains("why:"), "{text}");
    let (err, text) = mcp.call("blame", json!({ "path": "no/such/file.rs" }));
    assert!(err && !text.is_empty(), "{text}");
    mcp.finish();
}
