use std::fs;
use std::path::{Path, PathBuf};
use tracewise_core::model::Actor;
use tracewise_git::RepoPaths;

/// `--since`: an RFC 3339 time, or a whole number and a unit (`s`, `m`, `h`, `d`, `w`) counted back from now.
pub fn parse_since(since: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let s = since.trim();
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&chrono::Utc));
    }
    let (num, unit) = s.split_at(s.len().checked_sub(1)?);
    if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: i64 = num.parse().ok().filter(|n| *n <= 100_000)?;
    let span = match unit {
        "s" => chrono::Duration::seconds(n),
        "m" => chrono::Duration::minutes(n),
        "h" => chrono::Duration::hours(n),
        "d" => chrono::Duration::days(n),
        "w" => chrono::Duration::weeks(n),
        _ => return None,
    };
    Some(tracewise_core::clock::now() - span)
}

/// Exits with a message when `--since` is given and is not a valid duration or time.
pub fn require_valid_since(since: Option<&str>) {
    if let Some(v) = since.filter(|v| parse_since(v).is_none()) {
        eprintln!("tracewise: invalid --since '{v}': use a duration like 30m, 2h, 1d or 1w, or an RFC 3339 time");
        std::process::exit(2);
    }
}

pub fn normalize_path(path_str: &str, work_tree: &Path) -> String {
    tracewise_platform::paths::normalize_path(path_str, work_tree)
}

/// Normalises an external path relative to the work tree and verifies it is safe
/// (relative to work tree, no `..`, not outside the tree, not inside `.git`).
pub fn normalize_and_validate_path(path_str: &str, work_tree: &Path) -> Option<String> {
    if path_str.is_empty() || path_str.contains('\0') {
        return None;
    }
    let home_expanded;
    let path_str = match (path_str.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) if !home.is_empty() => {
            home_expanded = format!("{home}/{rest}");
            home_expanded.as_str()
        }
        _ => path_str,
    };
    let p = Path::new(path_str);
    let rel_str = if p.is_absolute() {
        if let Ok(stripped) = p.strip_prefix(work_tree) {
            stripped.to_string_lossy().to_string()
        } else if let Ok(wt_canon) = work_tree.canonicalize() {
            if let Ok(stripped) = p.strip_prefix(&wt_canon) {
                stripped.to_string_lossy().to_string()
            } else if let Ok(p_canon) = p.canonicalize() {
                if let Ok(stripped) = p_canon.strip_prefix(&wt_canon) {
                    stripped.to_string_lossy().to_string()
                } else {
                    return None;
                }
            } else {
                return None;
            }
        } else {
            return None;
        }
    } else {
        let mut clean_components = Vec::new();
        for c in p.components() {
            match c {
                std::path::Component::Normal(n) => clean_components.push(n),
                std::path::Component::CurDir => continue,
                std::path::Component::ParentDir => {
                    clean_components.pop()?;
                }
                _ => return None,
            }
        }
        if clean_components.is_empty() {
            return None;
        }
        let mut pb = std::path::PathBuf::new();
        for comp in clean_components {
            pb.push(comp);
        }
        pb.to_string_lossy().to_string()
    };

    if tracewise_core::share::is_safe_rel_path(&rel_str) {
        Some(rel_str)
    } else {
        None
    }
}

/// Seconds a lock lives without a heartbeat (any hook event of its session renews it). A finished or crashed agent
/// frees its files after this long; its Stop hook frees them at once.
pub fn lock_ttl_secs() -> u64 {
    std::env::var("TRACEWISE_LOCK_TTL_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(120)
}

pub fn get_human_actor() -> Actor {
    if let Some(actor) = Actor::from_env() {
        return actor;
    }
    human_actor_from_system()
}

/// The person at this machine (TRACEWISE_HUMAN, git's user.name, USER), ignoring any agent marker in the environment:
/// for a daemon that was started from an agent's shell.
pub fn human_actor_from_system() -> Actor {
    let name = std::env::var("TRACEWISE_HUMAN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::process::Command::new("git").args(["config", "user.name"]).output().ok().and_then(|out| {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
                None
            })
        })
        .or_else(|| std::env::var("USER").ok().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| "human".to_string());

    Actor { kind: "human".to_string(), name: Some(name), session: None }
}

pub fn is_daemon_running() -> bool {
    let tracewise_home = tracewise_core::get_tracewise_home();
    let pid_file = tracewise_home.join("daemon.pid");
    if let Ok(content) = fs::read_to_string(&pid_file) {
        if let Ok(pid) = content.trim().parse::<i32>() {
            return tracewise_platform::signal::is_daemon_pid(pid);
        }
    }
    false
}

/// `root` joined with a recorded path, or None when the path could reach outside `root` (or into `.git`).
pub fn safe_join(root: &std::path::Path, rel: &str) -> Option<std::path::PathBuf> {
    tracewise_core::share::is_safe_rel_path(rel).then(|| root.join(rel))
}

/// The repository's own work tree: for a linked worktree that is the main one (the project is shared).
pub fn main_work_tree(repo: &RepoPaths) -> PathBuf {
    if repo.git_common_dir.file_name().is_some_and(|n| n == ".git") {
        if let Some(parent) = repo.git_common_dir.parent() {
            return parent.to_path_buf();
        }
    }
    repo.work_tree.clone()
}

/// True in a folder that shares another folder's history without having adopted its own: it must record nothing there. The cheap
/// stamp check comes first; only on a mismatch is `copy_of` asked, which tells a copy (the original still holds the id) from a
/// moved folder (it re-stamps).
pub fn in_unadopted_copy(repo: &RepoPaths) -> bool {
    tracewise_core::identity::work_tree_of(&repo.project_dir()).is_some_and(|h| h != main_work_tree(repo)) && copy_of(repo).is_some()
}

/// `Some(original)` when this folder is an unadopted copy of another repository folder.
pub fn copy_of(repo: &RepoPaths) -> Option<PathBuf> {
    copy_of_in(repo, &tracewise_platform::paths::tracewise_home_dir())
}

/// The id a checkout at `folder` has: that of the project its marker names, or the v1 id file for a folder not moved yet.
fn id_at(home: &Path, folder: &Path) -> Option<String> {
    let read = |p: PathBuf| fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    match tracewise_git::read_marker(folder) {
        Some(marker) => read(home.join("projects").join(marker).join("id")),
        None => read(folder.join(".git/tracewise/id")),
    }
}

pub(crate) fn copy_of_in(repo: &RepoPaths, home: &Path) -> Option<PathBuf> {
    let data_dir = repo.project_dir_in(home);
    if !data_dir.join("tracewise.db").exists() {
        return None;
    }
    match tracewise_core::identity::check_copy(&data_dir, &main_work_tree(repo), &|folder| id_at(home, folder)) {
        tracewise_core::identity::CopyState::Copy { original } => Some(original),
        _ => None,
    }
}

/// True in a linked worktree of a recorded project whose own history has not started.
pub fn worktree_unstarted(repo: &RepoPaths) -> bool {
    repo.is_linked_worktree()
        && !repo.data_dir().join("tracewise.db").is_file()
        && repo.project_dir().join("tracewise.db").is_file()
        && std::env::var_os("TRACEWISE_NO_AUTO_INIT").is_none()
        && !in_unadopted_copy(repo)
}

/// Starts a linked worktree's history: its files are noted as they are now. Made aside and moved into place, so a process that is
/// stopped half way or a second one at the same moment never leaves a history that lacks files.
pub fn start_worktree(repo: &RepoPaths) -> std::io::Result<()> {
    use std::io::Write;
    let all = repo.project_dir().join("worktrees");
    let new_id = ulid::Ulid::new().to_string();
    let aside = all.join(format!(".{new_id}"));
    tracewise_platform::private::create_dir_all(&aside)?;
    let (branch, head) = tracewise_git::get_git_info(repo);
    let files = tracewise_git::walk_baseline_files(&repo.work_tree);
    let made = tracewise_core::record_baseline(&repo.work_tree, &aside, &branch, &head, &files).and_then(|_| {
        // a history that was deleted while the worktree stayed keeps the id it had
        let id = repo.worktree_id().unwrap_or(new_id);
        fs::rename(&aside, all.join(&id))?;
        if repo.worktree_id().is_none() {
            // whoever writes the id first owns the history
            if let Err(e) = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(repo.worktree_id_file())
                .and_then(|mut f| f.write_all(id.as_bytes()))
            {
                let _ = fs::remove_dir_all(all.join(&id));
                return Err(e);
            }
        }
        Ok(())
    });
    if made.is_err() {
        let _ = fs::remove_dir_all(&aside);
        return if repo.data_dir().join("tracewise.db").is_file() { Ok(()) } else { made };
    }
    if tracewise_core::repos::register(&repo.work_tree, &repo.data_dir()) {
        tracewise_core::repos::wake_daemon();
    }
    Ok(())
}

/// The same from a hook, which has milliseconds: another process does it, and the hook goes on.
pub fn start_worktree_in_background(repo: &RepoPaths) {
    let Ok(exe) = std::env::current_exe() else { return };
    let null = std::process::Stdio::null;
    let _ = std::process::Command::new(exe)
        .arg("-C")
        .arg(&repo.work_tree)
        .args(["status", "--json"])
        .stdin(null())
        .stdout(null())
        .stderr(null())
        .spawn();
}

fn lexical(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// For an agent's `cp`/`mv`: the destination when something from inside `work_tree` is copied or moved to a place
/// outside it that no tracked repository covers, so the copy would have no history.
pub fn export_destination(work_tree: &Path, cwd: &Path, tool: &str, args: &[String]) -> Option<PathBuf> {
    let (sources, dest) = tracewise_shim::copy_operands(tool, args)?;
    let abs = |p: &str| {
        let p = Path::new(p);
        lexical(&if p.is_absolute() { p.to_path_buf() } else { cwd.join(p) })
    };
    let work_tree = work_tree.canonicalize().unwrap_or_else(|_| work_tree.to_path_buf());
    let dest = abs(&dest);
    if dest.starts_with(&work_tree) || !sources.iter().any(|s| abs(s).starts_with(&work_tree)) {
        return None;
    }
    let tracked_there = dest.ancestors().any(|a| a.join(".git").join("tracewise").join("tracewise.db").exists());
    (!tracked_there).then_some(dest)
}

/// Writes "something left the repository" into the command history.
pub fn record_export(db: &tracewise_core::Database, actor: &Actor, tool: &str, args: &[String], dest: &Path) {
    let now = tracewise_core::clock::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let _ = db.insert_command(&tracewise_core::model::CommandRecord {
        id: ulid::Ulid::new().to_string(),
        kind: "export".to_string(),
        text: format!("export: {tool} {} (to {})", args.join(" "), dest.display()),
        cwd: std::env::current_dir().ok().map(|d| d.to_string_lossy().to_string()),
        actor: actor.clone(),
        start: now.clone(),
        end: now,
        exit_code: 0,
        changes: Vec::new(),
    });
}

/// Reasons mode for `actor`. An agent's `TRACEWISE_REASONS` is ignored, and the attempt is recorded as a command.
pub fn reasons_mode_for(db: &tracewise_core::Database, root: &std::path::Path, actor: &Actor) -> tracewise_core::ReasonsMode {
    let mode = tracewise_core::get_reasons_mode_for(root, actor);
    if actor.kind == "agent" {
        if let Ok(v) = std::env::var("TRACEWISE_REASONS") {
            if tracewise_core::ReasonsMode::parse(v.trim()) != Some(mode) {
                record_ignored_switch(db, actor, &format!("TRACEWISE_REASONS={v}"));
            }
        }
    }
    mode
}

/// Writes "an agent tried to use a gate switch" into the command history.
pub fn record_ignored_switch(db: &tracewise_core::Database, actor: &Actor, what: &str) {
    let now = tracewise_core::clock::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let _ = db.insert_command(&tracewise_core::model::CommandRecord {
        id: ulid::Ulid::new().to_string(),
        kind: "switch".to_string(),
        text: format!("{what} ignored: set by an agent"),
        cwd: std::env::current_dir().ok().map(|d| d.to_string_lossy().to_string()),
        actor: actor.clone(),
        start: now.clone(),
        end: now,
        exit_code: 0,
        changes: Vec::new(),
    });
}

#[cfg(test)]
#[path = "test_util.rs"]
mod tests;

/// A list read from this project's history database (empty when there is no history yet), printed as JSON or one line per item.
pub(crate) fn print_history_list<T: serde::Serialize, E>(
    json: bool,
    repo_paths: &RepoPaths,
    read: impl FnOnce(&tracewise_core::db::Database) -> Result<Vec<T>, E>,
    line: impl Fn(&T) -> String,
) {
    let db_path = repo_paths.data_dir().join("tracewise.db");
    let items = if db_path.exists() {
        tracewise_core::db::Database::open(&db_path).ok().and_then(|db| read(&db).ok()).unwrap_or_default()
    } else {
        Vec::new()
    };
    if json {
        println!("{}", serde_json::to_string(&items).unwrap_or_default());
    } else {
        for item in &items {
            println!("{}", line(item));
        }
    }
}
