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
        Client::start_in(repo, repo.dir(), args)
    }

    fn start_in(repo: &Repo, dir: &std::path::Path, args: &[&str]) -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tracewise"))
            .arg("mcp")
            .args(args)
            .current_dir(dir)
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

fn newest(repo: &Repo, path: &str) -> Value {
    repo.rows(&[]).into_iter().find(|r| r["path"] == path && r["op"] != "baseline").unwrap_or_else(|| panic!("no change for {path}"))
}

#[test]
fn an_agent_that_forgets_after_edit_is_settled_when_it_has_been_quiet() {
    let repo = repo();
    let mut mcp = Client::start(&repo, &["--agent", "copilot", "--settle", "1"]);
    mcp.request("initialize", json!({}));
    let (err, text) = mcp.call("before_edit", json!({ "files": ["new.txt", "a.txt"], "why": "create new.txt and tidy a.txt" }));
    assert!(!err && text.starts_with("ok. Call after_edit when done."), "{text}");
    repo.write("new.txt", "hello\n");
    repo.write("a.txt", "one\ntidied\n");
    // something reads the history meanwhile (the editor's extension, a person): it records the files as nobody's
    let log = repo.me(&["log"]);
    assert!(log.ok(), "{}", log.err);
    assert_eq!(newest(&repo, "new.txt")["actor"]["kind"], "ambiguous", "{}", newest(&repo, "new.txt"));
    // the agent never says it is done; after a second of quiet the server does it for the agent
    std::thread::sleep(std::time::Duration::from_millis(2600));
    for file in ["new.txt", "a.txt"] {
        let row = newest(&repo, file);
        // recorded by something else first and claimed by the agent afterwards: its, but not "exact"
        assert_eq!((row["actor"]["name"].as_str(), row["confidence"].as_str()), (Some("copilot"), Some("likely")), "{file}: {row}");
        assert_eq!(row["why"], "create new.txt and tidy a.txt", "{file}");
    }
    mcp.finish();
}

#[test]
fn closing_the_server_settles_an_open_task() {
    let repo = repo();
    let mut mcp = Client::start(&repo, &["--agent", "copilot", "--settle", "0"]);
    mcp.request("initialize", json!({}));
    mcp.call("before_edit", json!({ "files": ["a.txt"], "why": "rewrite a.txt completely" }));
    repo.write("a.txt", "rewritten\n");
    mcp.finish(); // the editor closes the server without after_edit
    let row = newest(&repo, "a.txt");
    assert_eq!((row["actor"]["name"].as_str(), row["why"].as_str()), (Some("copilot"), Some("rewrite a.txt completely")), "{row}");
}

#[test]
fn starting_another_task_settles_the_last_one() {
    let repo = repo();
    let mut mcp = Client::start(&repo, &["--agent", "copilot", "--settle", "0"]);
    mcp.request("initialize", json!({}));
    mcp.call("before_edit", json!({ "files": ["a.txt"], "why": "first task on a.txt" }));
    repo.write("a.txt", "first\n");
    mcp.call("before_edit", json!({ "files": ["b.txt"], "why": "second task on b.txt" }));
    let first = newest(&repo, "a.txt");
    assert_eq!((first["actor"]["name"].as_str(), first["why"].as_str()), (Some("copilot"), Some("first task on a.txt")), "{first}");
    repo.write("b.txt", "second\n");
    mcp.call("after_edit", json!({}));
    let second = newest(&repo, "b.txt");
    assert_eq!(second["why"], "second task on b.txt");
    mcp.finish();
}

#[test]
fn a_server_started_outside_the_project_finds_it_from_absolute_paths() {
    // Zed starts an extension's MCP server in a folder of its own, not in the project
    let repo = repo();
    let elsewhere = tempfile::tempdir().unwrap();
    let mut mcp = Client::start_in(&repo, elsewhere.path(), &["--agent", "zed"]);
    mcp.request("initialize", json!({}));
    let file = repo.dir().canonicalize().unwrap().join("a.txt");
    let file = file.to_str().unwrap();
    let (err, text) = mcp.call("before_edit", json!({ "files": [file], "why": "add a second line to a.txt" }));
    assert!(!err, "{text}");
    repo.write("a.txt", "one\nsecond\n");
    let (err, text) = mcp.call("after_edit", json!({ "files": [file] }));
    assert!(!err, "{text}");
    let (err, text) = mcp.call("why", json!({ "path": file, "line": 2 }));
    assert!(!err && text.contains("add a second line"), "{text}");
    mcp.finish();
    let row = newest(&repo, "a.txt");
    assert_eq!((row["actor"]["name"].as_str(), row["why"].as_str()), (Some("zed"), Some("add a second line to a.txt")), "{row}");
}

#[test]
fn zeds_paths_named_by_the_project_folder_get_the_reason() {
    // Zed's agent writes `tw/src/calculator.py` for `src/calculator.py` in the project folder `tw`
    let repo = repo();
    let name = repo.dir().file_name().unwrap().to_str().unwrap().to_string();
    let mut mcp = Client::start(&repo, &["--agent", "zed"]);
    mcp.request("initialize", json!({}));
    let zed_path = format!("{name}/src/calculator.py");
    let (err, text) = mcp.call("before_edit", json!({ "files": [zed_path], "why": "create a simple calculator" }));
    assert!(!err, "{text}");
    repo.write("src/calculator.py", "print(1 + 1)\n");
    let (err, text) = mcp.call("after_edit", json!({ "files": [zed_path] }));
    assert!(!err, "{text}");
    mcp.finish();
    let row = newest(&repo, "src/calculator.py");
    assert_eq!((row["actor"]["name"].as_str(), row["why"].as_str()), (Some("zed"), Some("create a simple calculator")), "{row}");
}
