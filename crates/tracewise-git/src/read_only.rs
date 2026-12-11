//! Read-only git command detection.

/// Returns the git subcommand name from arguments, skipping global git options.
pub fn find_subcommand<T: AsRef<str>>(args: &[T]) -> Option<(&str, usize)> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_ref();
        if arg == "-C" || arg == "-c" || arg == "--git-dir" || arg == "--work-tree" || arg == "--namespace" || arg == "--exec-path" {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        return Some((arg, i));
    }
    None
}

/// Returns true if the git invocation is a work-tree changing command that Tracewise records:
/// checkout, switch, reset, restore, merge, rebase, pull, stash (push/pop/apply/drop/clear/branch),
/// commit, apply, clean, cherry-pick, revert, am, mv, rm, sparse-checkout, submodule, bisect, read-tree, checkout-index.
pub fn is_worktree_mutating_git<T: AsRef<str>>(args: &[T]) -> bool {
    mutates(args, 2)
}

/// `depth` limits how many aliases are followed (an alias loop ends as read-only).
fn mutates<T: AsRef<str>>(args: &[T], depth: u8) -> bool {
    let (sub, idx) = match find_subcommand(args) {
        Some(s) => s,
        None => return false,
    };
    match sub {
        "checkout" | "switch" | "reset" | "restore" | "merge" | "rebase" | "pull" | "commit" | "apply" | "clean" | "cherry-pick"
        | "revert" | "am" | "mv" | "rm" | "sparse-checkout" | "submodule" | "bisect" | "read-tree" | "checkout-index" => true,
        "stash" => {
            // stash with 'list' or 'show' is read-only; all other stash actions mutate
            let mut i = idx + 1;
            while i < args.len() {
                let a = args[i].as_ref();
                if a.starts_with('-') {
                    i += 1;
                    continue;
                }
                if a == "list" || a == "show" {
                    return false;
                }
                break;
            }
            true
        }
        other if READ_ONLY.contains(&other) => false,
        other => depth > 0 && alias_mutates(other, args, idx, depth - 1),
    }
}

/// Git commands that never change the work tree: no alias lookup (and no extra process) for these.
const READ_ONLY: &[&str] = &[
    "status",
    "log",
    "diff",
    "show",
    "branch",
    "fetch",
    "add",
    "config",
    "rev-parse",
    "rev-list",
    "ls-files",
    "ls-tree",
    "cat-file",
    "blame",
    "grep",
    "describe",
    "tag",
    "remote",
    "for-each-ref",
    "worktree",
    "init",
    "clone",
    "push",
    "shortlog",
    "reflog",
    "merge-base",
    "symbolic-ref",
    "update-ref",
    "write-tree",
    "check-ignore",
    "var",
    "version",
    "help",
    "gc",
    "fsck",
    "archive",
    "format-patch",
    "name-rev",
    "diff-tree",
    "diff-index",
    "diff-files",
    "hash-object",
    "mktree",
    "show-ref",
    "ls-remote",
    "count-objects",
    "whatchanged",
    "stage",
    "notes",
    "maintenance",
    "prune",
    "repack",
    "pack-refs",
    "verify-pack",
    "bundle",
    "lfs",
];

/// A user alias (`git co` for `git checkout`) changes the work tree when what it runs does. A shell alias (`!...`) can run anything.
fn alias_mutates<T: AsRef<str>>(name: &str, args: &[T], idx: usize, depth: u8) -> bool {
    let mut cmd = std::process::Command::new("git");
    // the options before the subcommand (`-C dir`, `--git-dir=...`) say which repository's config to read
    cmd.args(args[..idx].iter().map(|a| a.as_ref())).args(["config", "--get", &format!("alias.{name}")]);
    let Some(out) = cmd.output().ok().filter(|o| o.status.success()) else { return false };
    let alias = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if alias.starts_with('!') {
        return true;
    }
    let mut expanded: Vec<String> = args[..idx].iter().map(|a| a.as_ref().to_string()).collect();
    expanded.extend(alias.split_whitespace().map(String::from));
    expanded.extend(args[idx + 1..].iter().map(|a| a.as_ref().to_string()));
    mutates(&expanded, depth)
}

/// Returns true if the git invocation is read-only (e.g. status, rev-parse, log, diff,
/// for-each-ref, stash list, worktree list, branch, config, etc.).
pub fn is_read_only_git<T: AsRef<str>>(args: &[T]) -> bool {
    let (sub, idx) = match find_subcommand(args) {
        Some(s) => s,
        None => return true,
    };
    if sub == "clone" {
        return false;
    }
    if sub == "worktree" {
        let mut i = idx + 1;
        while i < args.len() {
            let a = args[i].as_ref();
            if a.starts_with('-') {
                i += 1;
                continue;
            }
            if matches!(a, "add" | "remove" | "move" | "prune") {
                return false;
            }
            break;
        }
        return true;
    }
    !is_worktree_mutating_git(args)
}

#[cfg(test)]
#[path = "test_read_only.rs"]
mod tests;
