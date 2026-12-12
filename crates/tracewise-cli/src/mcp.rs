//! `tracewise mcp`: a Model Context Protocol server (JSON-RPC on standard input and output) for agents that live in an editor and
//! have no hooks: Cursor, Windsurf, Cline, Roo, Continue, Copilot's agent mode, Zed's agent. The editor starts it with the agent's
//! name (`tracewise mcp --agent cline`) and the agent calls five small tools:
//!
//! * `before_edit` says why, before editing: the reason is declared for those files and an edit window opens for this agent, so a
//!   save an editor reports meanwhile is this agent's, not the person's;
//! * `after_edit` closes the window and records the files as this agent's, with the declared reason;
//! * `why`, `blame` and `log` read the history, in a few lines each: this is context the agent pays for, so every answer is short.
//!
//! It holds no history. Reads run this same program (`tracewise -C <folder> blame <file> --json`); the two edit tools use the same
//! code as the hooks of Claude Code and Codex, so what is recorded is what a hook would have recorded.
use crate::hook::{execute_hook, HookInput};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const PROTOCOL: &str = "2025-03-26";
/// An answer longer than this is cut: the agent reads it as context.
const MAX_ANSWER: usize = 1500;
const MAX_WHY: usize = 300;
const MAX_FILES: usize = 40;

/// Agent names are file-name-like: what a person writes in a config, or the editor's client name, made safe.
/// How long one call of the program may take before it is stopped.
const CALL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(if cfg!(test) { 1 } else { 30 });

pub(crate) fn clean_agent(name: &str) -> String {
    let cleaned: String = name.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    let cleaned = cleaned.trim_matches('-').to_string();
    let cleaned: String = cleaned.chars().take(32).collect();
    if cleaned.is_empty() {
        "agent".to_string()
    } else {
        cleaned
    }
}

pub(crate) struct Server {
    /// Fixed by `--agent`; otherwise taken from the client's name at `initialize`.
    agent: String,
    fixed: bool,
    session: String,
    exe: PathBuf,
    /// Edit windows opened by `before_edit` that `after_edit` has not closed: the folder and the files of each.
    open: Vec<(PathBuf, Vec<String>)>,
}

impl Server {
    pub(crate) fn new(agent: Option<String>, exe: PathBuf) -> Self {
        let session = format!("mcp-{}", &ulid::Ulid::new().to_string()[18..]);
        match agent {
            Some(a) => Server { agent: clean_agent(&a), fixed: true, session, exe, open: Vec::new() },
            None => Server { agent: "agent".to_string(), fixed: false, session, exe, open: Vec::new() },
        }
    }

    #[cfg(test)]
    pub(crate) fn agent(&self) -> &str {
        &self.agent
    }

    /// The answer to one JSON-RPC message, or none for a notification.
    pub(crate) fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let reply = |result: Value| id.clone().map(|id| json!({ "jsonrpc": "2.0", "id": id, "result": result }));
        let error = |code: i64, message: &str| {
            id.clone().map(|id| json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }))
        };
        match method {
            "initialize" => {
                if !self.fixed {
                    if let Some(name) = msg.pointer("/params/clientInfo/name").and_then(Value::as_str) {
                        self.agent = clean_agent(name);
                    }
                }
                let wanted = msg.pointer("/params/protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL);
                reply(json!({
                    "protocolVersion": wanted,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "tracewise", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": INSTRUCTIONS,
                }))
            }
            "ping" => reply(json!({})),
            "tools/list" => reply(json!({ "tools": tools() })),
            "tools/call" => {
                let name = msg.pointer("/params/name").and_then(Value::as_str).unwrap_or("");
                let args = msg.pointer("/params/arguments").cloned().unwrap_or(json!({}));
                match self.call(name, &args) {
                    Ok(text) => reply(json!({ "content": [{ "type": "text", "text": text }] })),
                    Err(text) => reply(json!({ "content": [{ "type": "text", "text": text }], "isError": true })),
                }
            }
            _ if id.is_none() => None, // a notification (initialized, cancelled, ...): nothing to answer
            _ => error(-32601, "method not found"),
        }
    }

    fn call(&mut self, name: &str, args: &Value) -> Result<String, String> {
        let cwd = folder(args)?;
        let args = &with_project_paths(&cwd, args);
        match name {
            "before_edit" => self.before_edit(&cwd, args),
            "after_edit" => self.after_edit(&cwd, args),
            "why" => self.read(&cwd, &["why", "--", &target(args)?]).map(cut),
            "blame" => self.blame(&cwd, args),
            "log" => self.log(&cwd, args),
            other => Err(format!("unknown tool `{other}`")),
        }
    }

    /// Runs this program as the agent (declaring a reason) or as itself (reading), in `cwd`.
    fn run(&self, cwd: &Path, args: &[&str], as_agent: bool) -> Result<String, String> {
        let mut cmd = Command::new(&self.exe);
        cmd.arg("-C").arg(cwd).args(args);
        // an editor's own markers must not decide who this is: it is the agent the config named, or nobody
        for var in
            ["CLAUDECODE", "CLAUDE_CODE_SESSION_ID", "ANTIGRAVITY_AGENT", "ANTIGRAVITY_CONVERSATION_ID", "TRACEWISE_WHY", "TRACEWISE_ACTOR"]
        {
            cmd.env_remove(var);
        }
        if as_agent {
            cmd.env("TRACEWISE_ACTOR", format!("agent:{}:{}", self.agent, self.session));
        }
        // one stuck call (a lock that is never freed) must not stop every later call of this single-threaded server
        let child = cmd
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("could not run tracewise: {e}"))?;
        let pid = child.id();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        let out = match rx.recv_timeout(CALL_TIMEOUT) {
            Ok(out) => out.map_err(|e| format!("could not run tracewise: {e}"))?,
            Err(_) => {
                let _ = tracewise_platform::signal::kill_process(pid as i32);
                return Err(format!("tracewise did not answer within {} seconds", CALL_TIMEOUT.as_secs()));
            }
        };
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() { "tracewise failed".to_string() } else { cut(err) })
        }
    }

    fn read(&self, cwd: &Path, args: &[&str]) -> Result<String, String> {
        self.run(cwd, args, false)
    }

    fn before_edit(&mut self, cwd: &Path, args: &Value) -> Result<String, String> {
        let files = files(args)?;
        let why = args.get("why").and_then(Value::as_str).map(str::trim).unwrap_or("");
        if why.is_empty() || why.chars().count() > MAX_WHY {
            return Err(format!("why: say in one sentence (up to {MAX_WHY} characters) why these files will change"));
        }
        // a new task while the last one was never closed: the last one is over
        self.settle();
        let why_arg = format!("--why={why}");
        // `--before` takes the files itself: one named like an option gets a `./` so it cannot be read as one
        let safe: Vec<String> = files.iter().map(|f| if f.starts_with('-') { format!("./{f}") } else { f.clone() }).collect();
        let mut note = vec!["note", &why_arg, "--before"];
        note.extend(safe.iter().map(String::as_str));
        self.run(cwd, &note, true)?;
        let answer = self.hook(cwd, "pre-edit", &files)?;
        self.open.push((cwd.to_path_buf(), files));
        // the reminder costs a few tokens and is what makes an agent close the task
        Ok(match answer {
            Some(notice) => format!("ok. Call after_edit when done.\n{notice}"),
            None => "ok. Call after_edit when done.".to_string(),
        })
    }

    fn after_edit(&mut self, cwd: &Path, args: &Value) -> Result<String, String> {
        let files = if args.get("files").is_some() { files(args)? } else { Vec::new() };
        self.hook(cwd, "post-edit", &files)?;
        // what was just recorded is no longer waiting: all of it when no files were named, otherwise those files
        if files.is_empty() {
            self.open.clear();
        } else {
            for (_, open) in self.open.iter_mut() {
                open.retain(|f| !files.contains(f));
            }
            self.open.retain(|(_, open)| !open.is_empty());
        }
        Ok(if files.is_empty() { "recorded".to_string() } else { format!("recorded {}", files.join(", ")) })
    }

    /// Records what an agent that never called `after_edit` did: the files of every open window, as this agent's. It runs when the agent
    /// has been quiet for a while, when it starts another task, and when the editor closes the server. Without it an agent that forgets
    /// would leave its changes to be found later and called the person's or unclear.
    pub(crate) fn settle(&mut self) {
        for (cwd, files) in std::mem::take(&mut self.open) {
            let _ = self.hook(&cwd, "post-edit", &files);
        }
    }

    pub(crate) fn has_open_windows(&self) -> bool {
        !self.open.is_empty()
    }

    /// Runs one of the hook events for this agent; `Some(text)` is what the hook wants the agent told, an `Err` a refusal.
    fn hook(&self, cwd: &Path, event: &str, files: &[String]) -> Result<Option<String>, String> {
        let previous = std::env::current_dir().ok();
        std::env::set_current_dir(cwd).map_err(|e| format!("cannot enter {}: {e}", cwd.display()))?;
        let input = HookInput {
            agent: Some(self.agent.clone()),
            session: Some(self.session.clone()),
            paths: files.iter().map(|f| absolute(cwd, f)).collect(),
            command: None,
            cwd: Some(cwd.to_string_lossy().to_string()),
        };
        let out = execute_hook(event, input);
        if let Some(p) = previous {
            let _ = std::env::set_current_dir(p);
        }
        match out {
            Ok(o) if o.decision == "deny" => Err(cut(o.reason.unwrap_or_else(|| "refused".to_string()))),
            Ok(o) => Ok(o.notice.map(cut)),
            Err(e) => Err(cut(e)),
        }
    }

    fn blame(&self, cwd: &Path, args: &Value) -> Result<String, String> {
        let path = args.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()).ok_or("path: the file to look at")?;
        let json = self.read(cwd, &["blame", "--json", "--", path])?;
        let rows: Vec<Value> = serde_json::from_str(&json).map_err(|_| "blame did not answer with JSON".to_string())?;
        Ok(compact_blame(&rows, args.get("all").and_then(Value::as_bool).unwrap_or(false), chrono::Utc::now()))
    }

    fn log(&self, cwd: &Path, args: &Value) -> Result<String, String> {
        let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(10).clamp(1, 30).to_string();
        let mut cmd = vec!["log", "-l", &limit, "--json"];
        let path = args.get("path").and_then(Value::as_str).filter(|p| !p.is_empty());
        if let Some(p) = path {
            cmd.extend(["--", p]);
        }
        let json = self.read(cwd, &cmd)?;
        let rows: Vec<Value> = serde_json::from_str(&json).map_err(|_| "log did not answer with JSON".to_string())?;
        Ok(compact_log(&rows))
    }
}

/// Sent at `initialize`: clients that pass a server's instructions to the model need no rules file for these two calls.
const INSTRUCTIONS: &str = "Tracewise records who changed each line and why. Before you edit, create, delete or rename files, call \
before_edit with the files and one sentence saying why; when you are done with them, call after_edit. Use why, blame and log to \
learn why existing code is the way it is. Paths may be absolute.";

fn tools() -> Value {
    let cwd = json!({ "type": "string", "description": "Project folder; default: the folder of the first absolute file named, else where the server runs" });
    json!([
        {
            "name": "before_edit",
            "description": "Call before editing files: say why. Records the reason and marks the edits as yours.",
            "inputSchema": { "type": "object", "required": ["files", "why"], "properties": {
                "files": { "type": "array", "items": { "type": "string" }, "description": "Files you will change" },
                "why": { "type": "string", "description": "One sentence: why" },
                "cwd": cwd } }
        },
        {
            "name": "after_edit",
            "description": "Call when done editing: records your changes.",
            "inputSchema": { "type": "object", "properties": { "files": { "type": "array", "items": { "type": "string" } }, "cwd": cwd } }
        },
        {
            "name": "why",
            "description": "Why a line changed, and who changed it.",
            "inputSchema": { "type": "object", "required": ["path", "line"], "properties": { "path": { "type": "string" }, "line": { "type": "integer" }, "cwd": cwd } }
        },
        {
            "name": "blame",
            "description": "Who changed the lines of a file, and why. Short: runs of lines, changed lines only.",
            "inputSchema": { "type": "object", "required": ["path"], "properties": { "path": { "type": "string" }, "all": { "type": "boolean", "description": "Include unchanged lines" }, "cwd": cwd } }
        },
        {
            "name": "log",
            "description": "Recent changes, newest first (default 10).",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string" }, "limit": { "type": "integer" }, "cwd": cwd } }
        }
    ])
}

fn cut(text: String) -> String {
    if text.chars().count() <= MAX_ANSWER {
        text
    } else {
        let head: String = text.chars().take(MAX_ANSWER).collect();
        format!("{head}… (cut)")
    }
}

fn short(text: &str, max: usize) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= max {
        one_line
    } else {
        format!("{}…", one_line.chars().take(max - 1).collect::<String>())
    }
}

/// Where a call runs: `cwd` when given; else the folder of the first absolute file it names (an editor may start this server
/// outside the project, as Zed does); else where the server runs.
fn folder(args: &Value) -> Result<PathBuf, String> {
    match args.get("cwd").and_then(Value::as_str).filter(|c| !c.is_empty()) {
        Some(c) if Path::new(c).is_dir() => Ok(PathBuf::from(c)),
        Some(c) => Err(format!("cwd: {c} is not a folder")),
        None => match first_absolute(args) {
            Some(dir) => Ok(dir),
            None => std::env::current_dir().map_err(|e| e.to_string()),
        },
    }
}

/// The folder of the project `cwd` is in: the nearest one with `.git` or `.tracewiseproject`.
fn project_root(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors().find(|d| d.join(".git").exists() || d.join(".tracewiseproject").exists()).map(Path::to_path_buf)
}

/// A path as an agent wrote it, as a path Tracewise can use. Zed's agent names files by the project folder's name and then the
/// path inside it (`tw/src/a.py` for `src/a.py` in the folder `tw`); such a path becomes absolute, so it is the right file
/// whichever folder the server runs in. Any other path is left as it is.
fn project_path(cwd: &Path, path: &str) -> String {
    let (Some(root), false) = (project_root(cwd), Path::new(path).is_absolute()) else { return path.to_string() };
    let Some(name) = root.file_name().and_then(|n| n.to_str()) else { return path.to_string() };
    match path.split_once('/') {
        // a folder of that name inside the project, or the path as given, means the agent meant it as written
        Some((first, rest)) if first == name && !rest.is_empty() && !root.join(first).exists() && !cwd.join(path).exists() => {
            root.join(rest).to_string_lossy().into_owned()
        }
        _ => path.to_string(),
    }
}

fn with_project_paths(cwd: &Path, args: &Value) -> Value {
    let mut out = args.clone();
    if let Some(list) = out.get_mut("files").and_then(Value::as_array_mut) {
        for f in list.iter_mut() {
            if let Some(p) = f.as_str() {
                *f = Value::String(project_path(cwd, p));
            }
        }
    }
    if let Some(p) = out.get("path").and_then(Value::as_str).map(|p| project_path(cwd, p)) {
        out["path"] = Value::String(p);
    }
    out
}

/// The nearest existing folder above the first absolute path in `files` or `path` (a file the agent is about to create
/// does not exist yet, nor may its folder).
fn first_absolute(args: &Value) -> Option<PathBuf> {
    let named = args
        .get("files")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find_map(Value::as_str))
        .or_else(|| args.get("path").and_then(Value::as_str))?;
    let path = Path::new(named);
    if !path.is_absolute() {
        return None;
    }
    path.ancestors().skip(1).find(|p| p.is_dir()).map(Path::to_path_buf)
}

fn files(args: &Value) -> Result<Vec<String>, String> {
    let list: Vec<String> = args
        .get("files")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    if list.is_empty() || list.len() > MAX_FILES || list.iter().any(|f| f.is_empty() || f.len() > 500 || f.contains('\0')) {
        return Err(format!("files: one to {MAX_FILES} paths"));
    }
    Ok(list)
}

fn target(args: &Value) -> Result<String, String> {
    let path = args.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()).ok_or("path: the file to look at")?;
    let line = args.get("line").and_then(Value::as_u64).ok_or("line: the line number, from 1")?;
    Ok(format!("{path}:{line}"))
}

fn absolute(cwd: &Path, file: &str) -> String {
    let p = Path::new(file);
    if p.is_absolute() {
        file.to_string()
    } else {
        cwd.join(p).to_string_lossy().to_string()
    }
}

fn ago(iso: &str, now: chrono::DateTime<chrono::Utc>) -> String {
    let Ok(t) = chrono::DateTime::parse_from_rfc3339(iso) else { return String::new() };
    let secs = (now - t.with_timezone(&chrono::Utc)).num_seconds().max(0);
    match secs {
        0..=44 => "just now".to_string(),
        45..=3599 => format!("{}m ago", (secs + 30) / 60),
        3600..=86399 => format!("{}h ago", (secs + 1800) / 3600),
        _ => format!("{}d ago", (secs + 43200) / 86400),
    }
}

fn who(actor: &Value) -> String {
    match actor["kind"].as_str() {
        Some("agent") | Some("human") => actor["name"].as_str().unwrap_or("someone").to_string(),
        Some("baseline") => "before Tracewise".to_string(),
        Some("forgotten") => "older history (forgotten)".to_string(),
        Some(other) => other.to_string(),
        None => "unknown".to_string(),
    }
}

/// `L2-4 claude, 2h ago: "handle empty input"`: one line per run of lines one change wrote. Lines from before Tracewise are left
/// out unless asked for, and the list is capped: this is read as context.
pub(crate) fn compact_blame(rows: &[Value], all: bool, now: chrono::DateTime<chrono::Utc>) -> String {
    let mut runs: Vec<(usize, usize, &Value)> = Vec::new();
    for row in rows {
        let line = row["line"].as_u64().unwrap_or(0) as usize;
        match runs.last_mut() {
            Some(last) if last.2["change"] == row["change"] && last.1 + 1 == line => last.1 = line,
            _ => runs.push((line, line, row)),
        }
    }
    let total = runs.len();
    let mut shown: Vec<String> = runs
        .iter()
        .filter(|(_, _, r)| all || r["change"] != "baseline")
        .take(40)
        .map(|(a, b, r)| {
            let span = if a == b { format!("L{a}") } else { format!("L{a}-{b}") };
            let when = ago(r["time"].as_str().unwrap_or(""), now);
            let why = r["why"].as_str().map(|w| format!(": \"{}\"", short(w, 80))).unwrap_or_default();
            format!("{span} {}{}{why}", who(&r["actor"]), if when.is_empty() { String::new() } else { format!(", {when}") })
        })
        .collect();
    if shown.is_empty() {
        return format!("no recorded changes in {total} run{} of lines", if total == 1 { "" } else { "s" });
    }
    if runs.iter().filter(|(_, _, r)| all || r["change"] != "baseline").count() > 40 {
        shown.push("… more runs not shown".to_string());
    }
    shown.join("\n")
}

/// `#9 modify src/a.rs claude, 2h ago: "why"`: one line per change.
pub(crate) fn compact_log(rows: &[Value]) -> String {
    let now = chrono::Utc::now();
    let lines: Vec<String> = rows
        .iter()
        .filter(|r| r["op"] != "baseline")
        .map(|r| {
            let step = r["step"].as_u64().map(|n| format!("#{n} ")).unwrap_or_default();
            let when = ago(r["time"]["end"].as_str().unwrap_or(""), now);
            let why = r["why"].as_str().map(|w| format!(": \"{}\"", short(w, 80))).unwrap_or_default();
            format!("{step}{} {} {}, {when}{why}", r["op"].as_str().unwrap_or("?"), r["path"].as_str().unwrap_or("?"), who(&r["actor"]))
        })
        .collect();
    if lines.is_empty() {
        "no changes recorded yet".to_string()
    } else {
        lines.join("\n")
    }
}

/// How long an agent may be quiet, with an edit window open, before its changes are recorded for it.
pub const DEFAULT_SETTLE_SECS: u64 = 30;

/// Serves MCP on standard input and output until the editor closes it. `settle_secs` is how long a task with no call may stay open
/// before its changes are recorded as the agent's (0: never, until the next task or the end).
pub fn run_mcp(agent: Option<String>, settle_secs: u64) -> i32 {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("tracewise mcp: cannot find itself: {e}");
            return 1;
        }
    };
    let mut server = Server::new(agent, exe);
    // standard input is read on its own thread, so the loop can notice that the agent has gone quiet
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            match line {
                Ok(l) => {
                    if tx.send(l).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let mut out = io::stdout().lock();
    let mut last_call = std::time::Instant::now();
    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(500)) {
            Ok(line) => {
                last_call = std::time::Instant::now();
                if line.trim().is_empty() {
                    continue;
                }
                let answer = match serde_json::from_str::<Value>(&line) {
                    Ok(msg) => server.handle(&msg),
                    Err(_) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "parse error" } })),
                };
                last_call = std::time::Instant::now();
                if let Some(a) = answer {
                    if writeln!(out, "{a}").and_then(|_| out.flush()).is_err() {
                        break;
                    }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if settle_secs > 0 && server.has_open_windows() && last_call.elapsed() >= std::time::Duration::from_secs(settle_secs) {
                    server.settle();
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    server.settle();
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server::new(None, PathBuf::from("tracewise"))
    }

    #[test]
    fn the_agent_is_named_by_the_config_or_by_the_client() {
        let mut s = server();
        let init = s
            .handle(
                &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "clientInfo": { "name": "Visual Studio Code" } } }),
            )
            .unwrap();
        assert_eq!(s.agent(), "visual-studio-code");
        assert!(init["result"]["instructions"].as_str().unwrap().contains("before_edit"), "the instructions name the call to make first");
        let mut fixed = Server::new(Some("Cline".into()), PathBuf::from("tracewise"));
        fixed.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "clientInfo": { "name": "other" } } }));
        assert_eq!(fixed.agent(), "cline", "--agent wins over the client's name");
        assert_eq!(clean_agent("../../etc"), "etc");
        assert_eq!(clean_agent("   "), "agent");
    }

    #[test]
    fn initialize_answers_with_tools_and_a_notification_with_nothing() {
        let mut s = server();
        let r =
            s.handle(&json!({ "jsonrpc": "2.0", "id": 7, "method": "initialize", "params": { "protocolVersion": "2024-11-05" } })).unwrap();
        assert_eq!((r["id"].clone(), r["result"]["protocolVersion"].clone()), (json!(7), json!("2024-11-05")));
        assert!(r["result"]["capabilities"]["tools"].is_object());
        assert!(s.handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let list = s.handle(&json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/list" })).unwrap();
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["before_edit", "after_edit", "why", "blame", "log"]);
        let bad = s.handle(&json!({ "jsonrpc": "2.0", "id": 9, "method": "nope" })).unwrap();
        assert_eq!(bad["error"]["code"], -32601);
    }

    #[test]
    fn the_tool_descriptions_are_short_because_the_agent_pays_for_them() {
        let list = tools();
        let size = serde_json::to_string(&list).unwrap().len();
        assert!(size < 2400, "the whole tool list is {size} bytes");
        for t in list.as_array().unwrap() {
            assert!(t["description"].as_str().unwrap().len() < 100, "{}", t["name"]);
        }
    }

    #[test]
    fn bad_arguments_are_refused_before_anything_runs() {
        let mut s = server();
        for (name, args, expect) in [
            ("before_edit", json!({ "files": [], "why": "x" }), "files:"),
            ("before_edit", json!({ "files": ["a.rs"], "why": "" }), "why:"),
            ("before_edit", json!({ "files": ["a.rs"], "why": "x".repeat(400) }), "why:"),
            ("why", json!({ "path": "a.rs" }), "line:"),
            ("blame", json!({}), "path:"),
            ("before_edit", json!({ "files": ["a.rs"], "why": "fix", "cwd": "/no/such/folder" }), "not a folder"),
            ("nope", json!({}), "unknown tool"),
        ] {
            let r = s
                .handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }))
                .unwrap();
            assert_eq!(r["result"]["isError"], true, "{name} {args}");
            assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains(expect), "{name}: {r}");
        }
    }

    #[test]
    fn a_call_that_never_finishes_is_stopped_and_a_path_like_an_option_is_still_a_path() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let (fake, seen) = (d.path().join("fake"), d.path().join("seen"));
        // keeps its arguments, then hangs
        std::fs::write(&fake, format!("#!/bin/sh\necho \"$@\" > {}\nsleep 30\n", seen.display())).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let s = Server::new(None, fake);
        let started = std::time::Instant::now();
        let r = s.blame(d.path(), &json!({ "path": "--all" }));
        assert!(r.unwrap_err().contains("did not answer"), "the stuck call is reported");
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "and does not wait for it");
        assert!(std::fs::read_to_string(&seen).unwrap().contains("-- --all"), "the path comes after `--`");
    }

    #[test]
    fn blame_is_one_line_per_run_of_changed_lines_and_leaves_out_what_was_there_before() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-11-24T12:00:00Z").unwrap().with_timezone(&chrono::Utc);
        let row = |line: u64, change: &str, name: &str, kind: &str, why: Option<&str>| json!({ "line": line, "change": change, "actor": { "kind": kind, "name": name }, "time": "2026-11-24T10:00:00Z", "why": why });
        let rows = vec![
            row(1, "baseline", "baseline", "baseline", None),
            row(2, "C1", "claude", "agent", Some("handle empty input without panicking")),
            row(3, "C1", "claude", "agent", Some("handle empty input without panicking")),
            row(4, "baseline", "baseline", "baseline", None),
            row(5, "C2", "as", "human", None),
        ];
        assert_eq!(compact_blame(&rows, false, now), "L2-3 claude, 2h ago: \"handle empty input without panicking\"\nL5 as, 2h ago");
        assert!(compact_blame(&rows, true, now).starts_with("L1 before Tracewise"));
        assert_eq!(compact_blame(&rows[..1], false, now), "no recorded changes in 1 run of lines");
    }

    #[test]
    fn log_is_one_line_per_change_with_its_step_number() {
        let rows = vec![
            json!({ "step": 2, "op": "modify", "path": "a.rs", "actor": { "kind": "agent", "name": "cline" }, "time": { "end": "2026-11-24T10:00:00Z" }, "why": "rename it" }),
            json!({ "step": 1, "op": "baseline", "path": ".", "actor": { "kind": "baseline" }, "time": { "end": "2026-11-24T09:00:00Z" } }),
        ];
        let text = compact_log(&rows);
        assert!(text.starts_with("#2 modify a.rs cline, ") && text.ends_with(": \"rename it\""), "{text}");
        assert_eq!(text.lines().count(), 1, "the baseline is not listed");
    }

    #[test]
    fn long_answers_are_cut() {
        let cut_text = cut("x".repeat(5000));
        assert!(cut_text.chars().count() < 1600 && cut_text.ends_with("(cut)"));
        assert_eq!(short("a  b\n c", 20), "a b c");
    }

    #[test]
    fn without_cwd_an_absolute_file_names_the_folder() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("src")).unwrap();
        let new_file = d.path().join("src/new/deeper/file.rs");
        assert_eq!(folder(&json!({ "files": [new_file.to_str().unwrap()] })).unwrap(), d.path().join("src"));
        assert_eq!(folder(&json!({ "path": d.path().join("src/a.rs").to_str().unwrap() })).unwrap(), d.path().join("src"));
        assert_eq!(folder(&json!({ "files": ["relative.rs"] })).unwrap(), std::env::current_dir().unwrap());
        assert_eq!(folder(&json!({ "files": [new_file.to_str().unwrap()], "cwd": d.path().to_str().unwrap() })).unwrap(), d.path());
    }

    #[test]
    fn a_path_that_starts_with_the_project_folders_name_is_the_file_inside_it() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("tw");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        let abs = |p: &str| root.join(p).to_string_lossy().into_owned();
        assert_eq!(project_path(&root, "tw/src/calculator.py"), abs("src/calculator.py"), "Zed's way of naming a file, new or not");
        assert_eq!(project_path(&root.join("src"), "tw/src/a.py"), abs("src/a.py"), "from a folder inside the project too");
        assert_eq!(project_path(&root, "src/a.py"), "src/a.py");
        assert_eq!(project_path(&root, "tw"), "tw", "the folder name alone is not a file inside it");
        std::fs::create_dir_all(root.join("tw")).unwrap();
        assert_eq!(project_path(&root, "tw/x.py"), "tw/x.py", "a real folder named like the project is meant as written");
        let args = with_project_paths(&root, &json!({ "files": ["tw/a.py", "b.py"], "path": "tw/c.py", "why": "x" }));
        assert_eq!(args["files"][1], "b.py");
        assert_eq!(args["why"], "x");
    }
}
