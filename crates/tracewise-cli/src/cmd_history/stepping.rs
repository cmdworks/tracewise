//! `undo --steps N`, `undo --redo --steps N` and `undo --to STEP`: moving through the history a step at a time.
//!
//! The plan (which changes to take back, which undos to put back) comes from `tracewise_core::steps`. Each action then runs as the
//! ordinary `tracewise undo <id>` or `tracewise undo --redo <id>`, in a process of its own, so every one keeps the rules of the
//! single command (an agent may not undo a person's change, a conflict is refused) and records its own step. The first refusal
//! stops the run; what was done stays recorded, and the output says how far it got. The exception: `--steps` and `--to` pass
//! over a binary or oversize file, whose content was never recorded, leave it as it is and say so.
use super::*;
use tracewise_core::steps::{self, Action};

pub(crate) enum Mode {
    Back(usize),
    Forward(usize),
    To(usize),
    /// Take back one change together with what the scope asks for (`undo <id> --and after`).
    With(String, steps::Scope),
}

pub(crate) fn run_stepping(json: bool, repo_paths: &RepoPaths, mode: Mode, dry_run: bool) {
    let db_path = repo_paths.data_dir().join("tracewise.db");
    let all = match Database::open(&db_path).and_then(|d| d.list_changes(None, None)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("tracewise: cannot read the history: {e}");
            process::exit(1);
        }
    };
    let mut list = steps::steps(&all);
    if matches!(mode, Mode::With(_, steps::Scope::Dependent)) {
        // which lines a change really touched: the recorded hunks carry three lines of context, which would make every
        // change near another look dependent on it. Work them out again from the saved before and after texts.
        let blobs = BlobStore::new(&repo_paths.data_dir());
        let by_id: std::collections::HashMap<&str, &Change> = all.iter().map(|c| (c.id.as_str(), c)).collect();
        for step in list.iter_mut() {
            if let Some(c) = by_id.get(step.id.as_str()) {
                let read = |h: &Option<String>| h.as_deref().and_then(|h| blobs.read(h).ok());
                // a merged step has lost a version: its recorded line ranges are the best there is
                let none_or_read = |h: &Option<String>| match h {
                    None => Some(None),
                    Some(_) => read(h).map(Some),
                };
                if let (Some(before), Some(after)) = (none_or_read(&c.before), none_or_read(&c.after)) {
                    step.hunks = tracewise_core::diff::changed_lines(before.as_deref(), after.as_deref());
                }
            }
        }
    }
    let plan = match &mode {
        Mode::Back(n) => steps::plan_back(&list, *n),
        Mode::Forward(n) => steps::plan_forward(&list, *n),
        Mode::To(n) => match steps::plan_to(&list, *n) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("tracewise: {e}");
                process::exit(1);
            }
        },
        Mode::With(id, scope) => {
            let planned = match list.iter().find(|s| &s.id == id) {
                Some(step) => steps::plan_from(&list, step.n, *scope),
                None => Err("change not found".to_string()),
            };
            match planned {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("tracewise: {e}");
                    process::exit(1);
                }
            }
        }
    };
    let describe = |a: &Action| -> serde_json::Value {
        let (verb, id) = match a {
            Action::Undo(id) => ("undo", id),
            Action::Redo(id) => ("redo", id),
        };
        let step = list.iter().find(|s| &s.id == id);
        // a redo puts back the changes its undo took back: name those
        let of = match (a, step) {
            (Action::Redo(_), Some(u)) => {
                u.reverses.iter().filter_map(|r| list.iter().find(|s| &s.id == r)).map(|s| s.n).collect::<Vec<_>>()
            }
            _ => Vec::new(),
        };
        serde_json::json!({ "action": verb, "change": id, "step": step.map(|s| s.n), "path": step.map(|s| s.path.clone()), "of_steps": of })
    };
    let actions: Vec<serde_json::Value> = plan.iter().map(&describe).collect();

    if plan.is_empty() {
        let what = match mode {
            Mode::Back(_) => "nothing to go back: no change is in force",
            Mode::Forward(_) => "nothing to go forward: no undo is waiting",
            Mode::To(_) => "already there",
            Mode::With(..) => "nothing to take back",
        };
        if json {
            println!("{}", serde_json::json!({ "plan": [], "done": [], "failed": null, "dry_run": dry_run, "note": what }));
        } else {
            println!("{what}");
        }
        return;
    }

    if dry_run {
        if json {
            println!("{}", serde_json::json!({ "plan": actions, "done": [], "failed": null, "dry_run": true }));
        } else {
            for a in &actions {
                println!("would {}", plan_line(a));
            }
            println!(
                "{} step{} would be recorded; a conflict is reported when its step runs",
                actions.len(),
                if actions.len() == 1 { "" } else { "s" }
            );
        }
        return;
    }

    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("tracewise: cannot find itself to run the steps: {e}");
            process::exit(1);
        }
    };
    let mut done = Vec::new();
    let mut skipped = Vec::new();
    let mut failed: Option<serde_json::Value> = None;
    // going back N steps looks further than N when some cannot be taken back; `--and` names its changes, so none is passed over
    let (run, wanted, may_skip) = match &mode {
        Mode::Back(n) => (steps::plan_back(&list, usize::MAX), *n, true),
        Mode::To(_) => (plan.clone(), usize::MAX, true),
        _ => (plan.clone(), usize::MAX, false),
    };
    for action in &run {
        if done.len() == wanted {
            break;
        }
        let shown = describe(action);
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg("-C").arg(&repo_paths.work_tree).arg("--json").arg("undo");
        match action {
            Action::Undo(id) => cmd.arg(id),
            Action::Redo(id) => cmd.arg("--redo").arg(id),
        };
        let out = cmd.output();
        let (ok, message) = match out {
            Ok(o) if o.status.success() => {
                // `undo --redo` says "nothing to do" with a zero status when it could put nothing back
                let redone = |o: &std::process::Output| {
                    serde_json::from_slice::<serde_json::Value>(&o.stdout)
                        .is_ok_and(|v| v["redone"].as_array().is_some_and(|r| !r.is_empty()))
                };
                let nothing = matches!(action, Action::Redo(_)) && !redone(&o);
                (!nothing, if nothing { "nothing could be put back".to_string() } else { String::new() })
            }
            Ok(o) => (false, String::from_utf8_lossy(&o.stderr).trim().to_string()),
            Err(e) => (false, e.to_string()),
        };
        if ok {
            done.push(shown);
        } else if may_skip && content_was_never_recorded(&message) {
            skipped.push(shown);
        } else {
            failed = Some(serde_json::json!({ "step": shown, "message": message }));
            break;
        }
    }

    if json {
        println!("{}", serde_json::json!({ "plan": actions, "done": done, "skipped": skipped, "failed": failed, "dry_run": false }));
    } else {
        for a in &done {
            println!("{}", plan_line(a).replacen("undo ", "undid ", 1).replacen("redo ", "redid ", 1));
        }
        for a in &skipped {
            println!(
                "left as it is: #{} {} (binary or too large: its content is not recorded)",
                a["step"],
                a["path"].as_str().unwrap_or("")
            );
        }
        if let Some(f) = &failed {
            eprintln!(
                "tracewise: stopped at {}: {}\n{} of {} steps done; what was done is recorded and can be undone",
                plan_line(&f["step"]),
                f["message"].as_str().unwrap_or("refused"),
                done.len(),
                plan.len()
            );
        } else {
            println!("{} step{} recorded", done.len(), if done.len() == 1 { "" } else { "s" });
        }
    }
    if failed.is_some() {
        process::exit(1);
    }
}

/// Whether `undo` refused because there is no content to put back (see `check_path_binary_or_hash_only`).
fn content_was_never_recorded(message: &str) -> bool {
    message.contains("cannot undo: binary file") || message.contains("cannot undo: file was recorded by hash only")
}

/// `undo #7 src/parser.rs` or `redo #10 (puts back #9 src/parser.rs)`.
fn plan_line(a: &serde_json::Value) -> String {
    let verb = a["action"].as_str().unwrap_or("undo");
    let step = a["step"].as_u64().map(|n| format!("#{n}")).unwrap_or_else(|| "?".to_string());
    let path = a["path"].as_str().unwrap_or("");
    if verb == "redo" {
        let of: Vec<String> =
            a["of_steps"].as_array().map(|v| v.iter().filter_map(|n| n.as_u64()).map(|n| format!("#{n}")).collect()).unwrap_or_default();
        format!("redo {step} {path} (puts back {})", if of.is_empty() { "an undone change".to_string() } else { of.join(", ") })
    } else {
        format!("undo {step} {path}")
    }
}
