//! `tracewise ignore --prune`: removes the history of ignored (or chosen) paths.
use super::forget::{cutoff, finish, history_bytes, print_folders, print_sizes, unpushed};
use super::*;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, IsTerminal, Write};

pub(crate) struct PruneArgs {
    pub paths: Vec<String>,
    pub older_than: Option<String>,
    pub dry_run: bool,
    pub yes: bool,
    pub backup: Option<String>,
}

pub(super) fn fail(msg: &str, code: i32) -> ! {
    eprintln!("tracewise: {msg}");
    process::exit(code);
}

/// Asks on the terminal; without one, `--yes` is required. Exits when the answer is not yes.
pub(super) fn confirm(yes: bool, question: &str, refused: &str) {
    if yes {
        return;
    }
    if !std::io::stdin().is_terminal() {
        fail(&format!("pass --yes to {refused} without a terminal"), 1);
    }
    eprint!("{question} [y/N] ");
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().lock().read_line(&mut answer);
    if !answer.trim().eq_ignore_ascii_case("y") {
        fail(&format!("did not {refused}"), 1);
    }
}

/// Writes a copy of the database to `file` (which must not exist) before anything is changed.
pub(super) fn backup(db: &Database, file: Option<&str>) {
    let Some(file) = file else { return };
    if Path::new(file).exists() {
        fail(&format!("backup file {file} already exists"), 1);
    }
    if let Err(e) = db.backup_to(Path::new(file)) {
        fail(&format!("backup failed, nothing was changed: {e}"), 1);
    }
}

/// How many records are under paths that are ignored today (what `tracewise ignore --prune` would remove), for `tracewise doctor`'s alert.
pub(crate) fn candidates(repo_paths: &RepoPaths) -> usize {
    let Ok(db) = Database::open_hot(&repo_paths.data_dir().join("tracewise.db")) else { return 0 };
    let Ok(keys) = db.change_keys() else { return 0 };
    let mut rules = tracewise_core::ignore_rules::IgnoreRules::load(&repo_paths.work_tree);
    let mut ignored: HashMap<&str, bool> = HashMap::new();
    keys.iter().filter(|(_, path, _)| *ignored.entry(path.as_str()).or_insert_with(|| rules.is_ignored(Path::new(path)))).count()
}

pub(crate) fn run_prune(json: bool, repo_paths: &RepoPaths, args: PruneArgs) {
    // a dry run only reads, so an agent may look (the doctor alert points at it)
    if !args.dry_run && tracewise_core::model::Actor::from_env().is_some_and(|a| a.kind == "agent") {
        fail("refused: agents cannot prune history", 1);
    }
    let before = args.older_than.as_deref().map(cutoff);
    let data_dir = repo_paths.data_dir();
    let db = Database::open(&data_dir.join("tracewise.db")).unwrap_or_else(|e| fail(&format!("failed to open db: {e}"), 1));
    let mut rules = tracewise_core::ignore_rules::IgnoreRules::load(&repo_paths.work_tree);
    let mut ignored: HashMap<String, bool> = HashMap::new();
    let keys = db.change_keys().unwrap_or_else(|e| fail(&format!("prune failed: {e}"), 1));
    let mut ids: HashSet<String> = keys
        .into_iter()
        .filter(|(_, path, start)| {
            before.as_deref().is_none_or(|b| start.as_str() < b)
                && if args.paths.is_empty() {
                    *ignored.entry(path.clone()).or_insert_with(|| rules.is_ignored(Path::new(path)))
                } else {
                    args.paths.iter().any(|g| tracewise_core::glob_match(g, path))
                }
        })
        .map(|(id, _, _)| id)
        .collect();
    // with sharing on, the remote must already hold a record before it is removed here
    let unpushed = unpushed(&db, repo_paths);
    let found = ids.len();
    ids.retain(|id| !unpushed.contains(id));
    let skipped_unpushed = found - ids.len();

    let mut selector = if args.paths.is_empty() { "ignored".to_string() } else { format!("--path {}", args.paths.join(" ")) };
    if let Some(v) = &args.older_than {
        selector.push_str(&format!(" --older-than {v}"));
    }
    let actor = get_human_actor();
    let actor_name = actor.name.clone().unwrap_or_else(|| actor.kind.clone());
    let forget_state = args.paths.is_empty();
    let bytes_before = history_bytes(&data_dir);

    let preview =
        db.prune_changes(&ids, &actor_name, &selector, forget_state, true).unwrap_or_else(|e| fail(&format!("prune failed: {e}"), 1));
    let mut report = preview.clone();
    if !args.dry_run && preview.removed > 0 {
        confirm(
            args.yes,
            &format!("Remove {} record(s) in {} run(s) from the history? This cannot be undone.", preview.removed, preview.gaps),
            "prune",
        );
        backup(&db, args.backup.as_deref());
        report = db
            .prune_changes(&ids, &actor_name, &selector, forget_state, false)
            .unwrap_or_else(|e| fail(&format!("prune failed, nothing was removed: {e}"), 1));
        if let Err(e) = db.compact() {
            eprintln!("tracewise: pruned, but compacting the database failed: {e}");
        }
    }
    drop(db);
    let bytes_after = finish(repo_paths, args.dry_run || report.removed == 0, bytes_before);

    if json {
        println!(
            "{}",
            serde_json::json!({
                "removed": report.removed, "skipped_unpushed": skipped_unpushed, "gaps": report.gaps,
                "bytes_before": bytes_before, "bytes_after": bytes_after, "dry_run": args.dry_run, "folders": report.folders,
            })
        );
        return;
    }
    let verb = if args.dry_run { "Would remove" } else { "Removed" };
    println!("{verb} {} record(s) in {} run(s) ({selector})", report.removed, report.gaps);
    print_folders(&report.folders);
    if skipped_unpushed > 0 {
        println!("Skipped {skipped_unpushed} record(s) not pushed to the remote yet");
    }
    print_sizes(args.dry_run, report.removed, bytes_before, bytes_after);
}
