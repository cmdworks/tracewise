//! Commands: Init, Status, Log, Show, Scan, Blame, Why, Diff, Undo, Restore, Gc, Verify.
use super::*;

pub(crate) mod forget;
pub(crate) mod ignore;
pub(crate) mod inspect;
pub(crate) mod prune;
pub(crate) mod redo;
pub(crate) mod repo;
pub(crate) mod report;
pub(crate) mod revert;
pub(crate) mod stepping;
#[cfg(test)]
mod tests;

pub(crate) use inspect::*;
pub(crate) use redo::*;
pub(crate) use repo::*;
pub(crate) use revert::*;

/// A path as the commands want it, relative to the project: an editor hands over an absolute one (in either spelling of the folder).
fn rel(repo_paths: &RepoPaths, path: &str) -> String {
    util::normalize_path(path, &repo_paths.work_tree)
}

/// `<path>:<line>` with the path made relative.
fn rel_target(repo_paths: &RepoPaths, target: &str) -> String {
    match target.rsplit_once(':') {
        Some((path, line)) if line.chars().all(|c| c.is_ascii_digit()) && !line.is_empty() => format!("{}:{line}", rel(repo_paths, path)),
        _ => target.to_string(),
    }
}

pub(crate) fn run(json: bool, repo_paths: &RepoPaths, command: Commands) {
    match command {
        Commands::Status { path: None, .. } => run_status(json, repo_paths),
        Commands::Status { path: Some(path), limit } => run_file(json, repo_paths, rel(repo_paths, &path), limit),
        Commands::Scan => run_scan(json, repo_paths),
        Commands::Record { source, paths } => run_record(json, repo_paths, source, paths),
        Commands::Ignore { patterns, prune, paths, older_than, dry_run, yes, backup } => {
            if patterns.is_empty() && !prune {
                eprintln!("tracewise: ignore needs patterns to add, or --prune");
                process::exit(2);
            }
            if !patterns.is_empty() {
                ignore::run_ignore(json, repo_paths, patterns);
            }
            if prune {
                prune::run_prune(json, repo_paths, prune::PruneArgs { paths, older_than, dry_run, yes, backup })
            }
        }
        Commands::Forget { ids, paths, older_than, actor, intent, session, command, merge, keep_last, dry_run, yes, backup } => {
            forget::run_forget(
                json,
                repo_paths,
                forget::ForgetArgs {
                    ids,
                    paths: paths.iter().map(|p| rel(repo_paths, p)).collect(),
                    older_than,
                    target: revert::Target::new(actor, intent, session).with_command(command),
                    merge,
                    keep_last,
                    dry_run,
                    yes,
                    backup,
                },
            )
        }
        Commands::Log { path, limit, actor, since, grep, after, group, md, intent, session, unfold, fold_after } => {
            util::require_valid_since(since.as_deref());
            if md {
                return report::run_report(json, repo_paths, revert::Target::new(actor, intent, session), since);
            }
            util::require_valid_since(Some(&fold_after).filter(|a| a.as_str() != "0").map(String::as_str));
            run_log(
                json,
                repo_paths,
                path.map(|p| rel(repo_paths, &p)),
                limit,
                inspect::LogFilter { actor, since, grep, after, group, unfold, fold_after },
            )
        }
        Commands::Show { id } => run_show(json, repo_paths, id),
        Commands::Blame { path, at } => run_blame(json, repo_paths, rel(repo_paths, &path), at),
        Commands::Why { target } => run_why(json, repo_paths, rel_target(repo_paths, &target)),
        Commands::Diff { since, path } => {
            util::require_valid_since(since.as_deref());
            run_diff(json, repo_paths, since, path.map(|p| rel(repo_paths, &p)))
        }
        Commands::Undo { id, actor, intent, session, command, since, dry_run, strict, redo, steps, to, and } => {
            if let Some(scope) = and {
                let other = actor.is_some()
                    || intent.is_some()
                    || session.is_some()
                    || command.is_some()
                    || since.is_some()
                    || steps.is_some()
                    || to.is_some()
                    || redo
                    || strict;
                let Some(id) = id.filter(|_| !other) else {
                    eprintln!("tracewise: --and goes with one change id and nothing else: tracewise undo <change id> --and dependent|same-files|after");
                    process::exit(2);
                };
                let scope = scope.parse::<tracewise_core::steps::Scope>().unwrap_or_else(|e| {
                    eprintln!("tracewise: {e}");
                    process::exit(2);
                });
                return stepping::run_stepping(json, repo_paths, stepping::Mode::With(id, scope), dry_run);
            }
            if steps.is_some() || to.is_some() {
                let other =
                    id.is_some() || actor.is_some() || intent.is_some() || session.is_some() || command.is_some() || since.is_some();
                if other || (steps.is_some() && to.is_some()) || (to.is_some() && redo) {
                    eprintln!("tracewise: --steps and --to stand alone: they take no change id, --actor, --intent, --session, --command or --since, and --to is not used with --redo");
                    process::exit(2);
                }
                let mode = match (steps, to) {
                    (Some(n), _) if redo => stepping::Mode::Forward(n),
                    (Some(n), _) => stepping::Mode::Back(n),
                    (_, Some(n)) => stepping::Mode::To(n),
                    _ => unreachable!(),
                };
                return stepping::run_stepping(json, repo_paths, mode, dry_run);
            }
            if redo {
                let Some(id) = id else {
                    eprintln!("tracewise: undo --redo needs the id of the undo to redo");
                    process::exit(2);
                };
                return run_redo(json, repo_paths, id, dry_run);
            }
            util::require_valid_since(since.as_deref());
            run_undo(json, repo_paths, id, revert::Target::new(actor, intent, session).with_command(command), since, dry_run, strict)
        }
        Commands::Restore { path, at } => {
            let Some(at) = at else {
                eprintln!(
                    "tracewise: restore needs a version: `tracewise restore {path} --at <change id>` (ids are in `tracewise log {path}`)"
                );
                process::exit(2);
            };
            run_restore(json, repo_paths, rel(repo_paths, &path), at)
        }
        _ => unreachable!("dispatched to the wrong group"),
    }
}
