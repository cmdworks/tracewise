//! `tracewise forget`: makes the history smaller. It deletes the records chosen (as `ignore --prune` does), or with `--merge`
//! keeps every record and lets go of the file versions inside runs of them. Either way the versions no record needs are then
//! deleted and the database is compacted.
use super::prune::{backup, confirm, fail};
use super::*;
use std::collections::HashSet;
use tracewise_core::db::Group;

pub(crate) struct ForgetArgs {
    pub ids: Vec<String>,
    pub paths: Vec<String>,
    pub older_than: Option<String>,
    pub target: revert::Target,
    pub merge: Option<String>,
    pub keep_last: Option<usize>,
    pub dry_run: bool,
    pub yes: bool,
    pub backup: Option<String>,
}

/// The database and the version store together.
pub(crate) fn history_bytes(data_dir: &Path) -> u64 {
    let db: u64 = ["tracewise.db", "tracewise.db-wal"].iter().filter_map(|f| fs::metadata(data_dir.join(f)).ok()).map(|m| m.len()).sum();
    db + BlobStore::new(data_dir).du()
}

pub(crate) fn human_bytes(n: u64) -> String {
    match n {
        n if n >= 1 << 30 => format!("{:.1} GB", n as f64 / (1u64 << 30) as f64),
        n if n >= 1 << 20 => format!("{:.1} MB", n as f64 / (1u64 << 20) as f64),
        n if n >= 1 << 10 => format!("{:.1} KB", n as f64 / 1024.0),
        n => format!("{n} bytes"),
    }
}

/// The time before which records may be forgotten, from `--older-than`.
pub(crate) fn cutoff(older_than: &str) -> String {
    match tracewise_core::db::parse_retention_duration(older_than) {
        Some(d) => (tracewise_core::clock::now() - d).to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        None => fail(&format!("invalid --older-than '{older_than}': use a duration like 12h, 30d, 12w, 6m or 1y"), 2),
    }
}

/// The records that are not on the remote yet, when this project shares its history: they stay until they are pushed.
pub(crate) fn unpushed(db: &Database, repo_paths: &RepoPaths) -> HashSet<String> {
    if tracewise_core::share::read_tracewiseconfig(&repo_paths.work_tree).is_none() {
        return HashSet::new();
    }
    let pushed = db.pushed_change_ids().unwrap_or_default();
    db.change_keys().unwrap_or_default().into_iter().map(|(id, _, _)| id).filter(|id| !pushed.contains(id)).collect()
}

pub(crate) fn run_forget(json: bool, repo_paths: &RepoPaths, args: ForgetArgs) {
    if !args.dry_run && tracewise_core::model::Actor::from_env().is_some_and(|a| a.kind == "agent") {
        fail("refused: agents cannot forget history", 1);
    }
    let merge = args.merge.as_deref().map(|m| m.parse::<Group>().unwrap_or_else(|e| fail(&e, 2)));
    if args.keep_last == Some(0) {
        fail("--keep-last needs 1 or more: the number of each file's newest records to keep", 2);
    }
    let chosen =
        !args.ids.is_empty() || !args.paths.is_empty() || args.older_than.is_some() || args.target.is_set() || args.keep_last.is_some();
    if merge.is_none() && !chosen {
        fail(
            "forget needs to know what to delete: change ids, --keep-last, --path, --older-than, --actor, --intent, --session or \
             --command (or --merge to keep every record and let go of versions inside runs)",
            2,
        );
    }
    // a merge never touches the newest month unless told to
    let older_than = args.older_than.clone().or_else(|| merge.map(|_| "30d".to_string()));
    let before = older_than.as_deref().map(cutoff);

    let data_dir = repo_paths.data_dir();
    let db = Database::open(&data_dir.join("tracewise.db")).unwrap_or_else(|e| fail(&format!("failed to open db: {e}"), 1));
    let unpushed = unpushed(&db, repo_paths);
    let ids: HashSet<&str> = args.ids.iter().map(String::as_str).collect();
    // the baseline (where the history starts) is never forgotten, whatever is chosen
    let wanted = |c: &Change| {
        c.op != "baseline"
            && (ids.is_empty() || ids.contains(c.id.as_str()))
            && before.as_deref().is_none_or(|b| c.time.start.as_str() < b)
            && (args.paths.is_empty() || args.paths.iter().any(|g| tracewise_core::glob_match(g, &c.path)))
            && args.target.matches(c)
    };
    let mut selector: Vec<String> = args.ids.clone();
    selector.extend(args.paths.iter().map(|p| format!("--path {p}")));
    if let Some(o) = &older_than {
        selector.push(format!("--older-than {o}"));
    }
    if args.target.is_set() {
        selector.push("(actor/task/session/command)".to_string());
    }
    if let Some(n) = args.keep_last {
        selector.push(format!("--keep-last {n}"));
    }
    let selector = selector.join(" ");
    let actor = get_human_actor();
    let actor_name = actor.name.clone().unwrap_or_else(|| actor.kind.clone());
    let bytes_before = history_bytes(&data_dir);

    match merge {
        Some(group) => {
            let eligible = |c: &Change| wanted(c) && !unpushed.contains(&c.id);
            let preview = db
                .merge_versions(group, &eligible, &actor_name, &selector, true)
                .unwrap_or_else(|e| fail(&format!("merge failed: {e}"), 1));
            let mut report = preview.clone();
            if !args.dry_run && preview.versions > 0 {
                confirm(
                    args.yes,
                    &format!(
                        "Merge {} run(s) of {} record(s) {}, letting go of {} version(s)? Every record stays; a merged step can no \
                         longer be undone or restored on its own.",
                        preview.runs,
                        preview.records,
                        group.describe(),
                        preview.versions
                    ),
                    "merge",
                );
                backup(&db, args.backup.as_deref());
                report = db
                    .merge_versions(group, &eligible, &actor_name, &selector, false)
                    .unwrap_or_else(|e| fail(&format!("merge failed, nothing was changed: {e}"), 1));
            }
            drop(db);
            let bytes_after = finish(repo_paths, args.dry_run || report.versions == 0, bytes_before);
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "merged_by": group.name(), "runs": report.runs, "records": report.records, "versions": report.versions,
                        "folders": report.folders, "dry_run": args.dry_run, "bytes_before": bytes_before, "bytes_after": bytes_after,
                    })
                );
                return;
            }
            let verb = if args.dry_run { "Would merge" } else { "Merged" };
            println!(
                "{verb} {} run(s) of {} record(s) {}: {} version(s) let go, every record kept",
                report.runs,
                report.records,
                group.describe(),
                report.versions
            );
            print_folders(&report.folders);
            print_sizes(args.dry_run, report.versions, bytes_before, bytes_after);
        }
        None => {
            let all = db.change_heads().unwrap_or_else(|e| fail(&format!("forget failed: {e}"), 1));
            let picked = forgettable(&all, args.keep_last, &wanted);
            let known: HashSet<&str> = all.iter().map(|c| c.id.as_str()).collect();
            if let Some(id) = args.ids.iter().find(|id| !known.contains(id.as_str())) {
                fail(&format!("change not found: {id}"), 1);
            }
            let skipped_unpushed = picked.iter().filter(|id| unpushed.contains(*id)).count();
            let picked: HashSet<String> = picked.into_iter().filter(|id| !unpushed.contains(id)).collect();
            let preview =
                db.prune_changes(&picked, &actor_name, &selector, false, true).unwrap_or_else(|e| fail(&format!("forget failed: {e}"), 1));
            let mut report = preview.clone();
            if !args.dry_run && preview.removed > 0 {
                confirm(args.yes, &format!("Delete {} record(s) from the history? This cannot be undone.", preview.removed), "forget");
                backup(&db, args.backup.as_deref());
                report = db
                    .prune_changes(&picked, &actor_name, &selector, false, false)
                    .unwrap_or_else(|e| fail(&format!("forget failed, nothing was deleted: {e}"), 1));
                if let Err(e) = db.compact() {
                    eprintln!("tracewise: deleted, but compacting the database failed: {e}");
                }
            }
            drop(db);
            let bytes_after = finish(repo_paths, args.dry_run || report.removed == 0, bytes_before);
            let kept_newest = picked.len() - preview.removed;
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "removed": report.removed, "skipped_unpushed": skipped_unpushed, "kept_newest": kept_newest,
                        "folders": report.folders, "dry_run": args.dry_run, "bytes_before": bytes_before, "bytes_after": bytes_after,
                    })
                );
                return;
            }
            let verb = if args.dry_run { "Would delete" } else { "Deleted" };
            println!("{verb} {} record(s)", report.removed);
            print_folders(&report.folders);
            if kept_newest > 0 {
                println!("Kept {kept_newest} record(s): the newest record, and history from before the fingerprint chain, always stay");
            }
            if skipped_unpushed > 0 {
                println!("Skipped {skipped_unpushed} record(s) not pushed to the remote yet");
            }
            print_sizes(args.dry_run, report.removed, bytes_before, bytes_after);
        }
    }
}

/// Deletes the versions nobody needs now (unless nothing changed) and returns the history's size after.
pub(super) fn finish(repo_paths: &RepoPaths, nothing_changed: bool, bytes_before: u64) -> u64 {
    if nothing_changed {
        return bytes_before;
    }
    if let Err(e) = free_space(repo_paths) {
        eprintln!("tracewise: the history changed, but deleting the versions no record needs failed: {e}; run `tracewise doctor --gc`");
    }
    history_bytes(&repo_paths.data_dir())
}

pub(super) fn print_folders(folders: &std::collections::BTreeMap<String, usize>) {
    let mut list: Vec<_> = folders.iter().collect();
    list.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (name, n) in list.iter().take(10) {
        println!("  {n:>8}  {name}");
    }
}

pub(super) fn print_sizes(dry_run: bool, changed: usize, before: u64, after: u64) {
    if dry_run {
        println!("History now: {} (nothing changed: --dry-run)", human_bytes(before));
    } else if changed > 0 {
        println!("History: {} -> {}", human_bytes(before), human_bytes(after));
        let recent = "versions written in the last hour stay until the next `tracewise doctor --gc`";
        println!("({recent})");
    }
}

/// The records `wanted` picks, less each file's `keep_last` newest ones: what `forget` and `history.keep` delete.
fn forgettable(all: &[Change], keep_last: Option<usize>, wanted: &dyn Fn(&Change) -> bool) -> HashSet<String> {
    let newest = keep_last.map(|n| newest_of_each_file(all, n)).unwrap_or_default();
    all.iter().filter(|c| wanted(c) && !newest.contains(c.id.as_str())).map(|c| c.id.clone()).collect()
}

/// The ids of each file's `n` newest records (by time): what `--keep-last n` never deletes.
fn newest_of_each_file(all: &[Change], n: usize) -> HashSet<&str> {
    let mut by_path: std::collections::HashMap<&str, Vec<&Change>> = std::collections::HashMap::new();
    for c in all.iter().filter(|c| c.op != "baseline") {
        by_path.entry(c.path.as_str()).or_default().push(c);
    }
    let mut keep = HashSet::new();
    for list in by_path.values_mut() {
        list.sort_by(|a, b| (&b.time.start, &b.id).cmp(&(&a.time.start, &a.id)));
        keep.extend(list.iter().take(n).map(|c| c.id.as_str()));
    }
    keep
}

/// One step of `history.keep`: merge older records, or keep only each file's newest ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keep {
    Merge(Group),
    Last(usize),
}

/// `history.keep`: `all` (the default), or steps `<age>:<what>` separated by commas, e.g. `30d:task,180d:last5`: records older
/// than 30 days are merged by task, and of those older than 180 days only each file's newest 5 stay.
pub(crate) fn parse_keep(v: &str) -> Result<Vec<(String, Keep)>, String> {
    let v = v.trim();
    if v.is_empty() || v == "all" {
        return Ok(Vec::new());
    }
    v.split(',')
        .map(|step| {
            let (age, what) = step.trim().split_once(':').ok_or(format!("'{step}' is not <age>:<what>, like 30d:task or 90d:last5"))?;
            if tracewise_core::db::parse_retention_duration(age.trim()).is_none() {
                return Err(format!("'{age}' is not an age like 30d or 12w"));
            }
            let what = what.trim();
            let keep = match what.strip_prefix("last") {
                Some(n) => match n.parse::<usize>() {
                    Ok(n) if n >= 1 => Keep::Last(n),
                    _ => return Err(format!("'{what}' is not last<N> with N 1 or more, like last5")),
                },
                None => Keep::Merge(what.parse::<Group>()?),
            };
            Ok((age.trim().to_string(), keep))
        })
        .collect()
}

/// What one step of `history.keep` did.
pub(crate) struct KeepDone {
    pub what: String,
    pub versions: usize,
    pub removed: usize,
}

/// Merges what `history.keep` asks for (nothing by default). Records not pushed yet stay when the project shares its history.
pub(crate) fn apply_keep_rule(repo_paths: &RepoPaths) -> Vec<KeepDone> {
    let rule = tracewise_core::reasons::config_value(&repo_paths.work_tree, "history", "keep").unwrap_or_default();
    let steps = match parse_keep(&rule) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tracewise: history.keep is ignored: {e}");
            return Vec::new();
        }
    };
    if steps.is_empty() {
        return Vec::new();
    }
    let Ok(db) = Database::open(&repo_paths.data_dir().join("tracewise.db")) else { return Vec::new() };
    let unpushed = unpushed(&db, repo_paths);
    let mut done = Vec::new();
    for (age, keep) in steps {
        let before = cutoff(&age);
        let eligible = |c: &Change| c.time.start.as_str() < before.as_str() && !unpushed.contains(&c.id);
        match keep {
            Keep::Merge(group) => {
                match db.merge_versions(group, &eligible, "history.keep", &format!("history.keep {age}:{}", group.name()), false) {
                    Ok(r) if r.versions > 0 => {
                        done.push(KeepDone { what: format!("merged {}", group.describe()), versions: r.versions, removed: 0 })
                    }
                    Ok(_) => {}
                    Err(e) => eprintln!("tracewise: history.keep could not merge {}: {e}", group.describe()),
                }
            }
            Keep::Last(n) => {
                let all = db.change_heads().unwrap_or_default();
                let ids = forgettable(&all, Some(n), &|c: &Change| c.op != "baseline" && eligible(c));
                match db.prune_changes(&ids, "history.keep", &format!("history.keep {age}:last{n}"), false, false) {
                    Ok(r) if r.removed > 0 => {
                        let _ = db.compact();
                        done.push(KeepDone { what: format!("kept the last {n} of each file"), versions: 0, removed: r.removed })
                    }
                    Ok(_) => {}
                    Err(e) => eprintln!("tracewise: history.keep could not keep the last {n}: {e}"),
                }
            }
        }
    }
    done
}

/// With `history.gc_above` set and the history bigger than that, starts `tracewise doctor --gc` in the background, at most
/// once a day (the day is counted from the last check, so a small history is not measured on every command).
pub(crate) fn maybe_start_auto_gc(repo_paths: &RepoPaths) {
    let Some(limit) = tracewise_core::reasons::config_value(&repo_paths.work_tree, "history", "gc_above")
        .filter(|v| v != "off")
        .and_then(|v| tracewise_core::blob::parse_size_bytes(&v))
    else {
        return;
    };
    let data_dir = repo_paths.data_dir();
    let stamp = data_dir.join("auto-gc");
    let day = std::time::Duration::from_secs(24 * 3600);
    let recent = fs::metadata(&stamp).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < day));
    if recent {
        return;
    }
    let _ = fs::write(&stamp, tracewise_core::clock::now_text());
    if history_bytes(&data_dir) <= limit {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = std::process::Command::new(exe)
        .arg("-C")
        .arg(&repo_paths.work_tree)
        .args(["doctor", "--gc"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}
