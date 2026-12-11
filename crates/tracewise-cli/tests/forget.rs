//! `tracewise forget` makes the history smaller: deleting records, or merging runs of them (every record stays, the versions
//! inside a run go), then deleting the versions nobody needs. `doctor --verify` passes after both, and a merged run can still
//! be undone as a whole.
mod common;
use common::{Repo, Run};

/// Far enough ahead that every record is older than any `--older-than`.
const LATER: (&str, &str) = ("TRACEWISE_NOW", "2099-01-01T00:00:00Z");
/// Lets gc delete versions written a moment ago (in real use it waits an hour, for saves still writing their record).
const NO_GRACE: (&str, &str) = ("TRACEWISE_GC_GRACE_SECS", "0");

fn me(repo: &Repo, args: &[&str]) -> Run {
    repo.with("human:me", args, None, &[LATER, NO_GRACE])
}

/// Text that does not compress away, so freed space shows.
fn text(n: usize) -> String {
    (0..400).map(|i| format!("line {i} of version {n}: {:x}\n", (i * 7919 + n * 104729) % 1_000_003)).collect()
}

/// a.txt edited six times by one agent session, then one edit of b.txt by me (the newest record is never deleted).
fn repo() -> (Repo, Vec<String>) {
    let repo = Repo::uninitialised("");
    repo.write("a.txt", &text(0));
    repo.write("b.txt", "b\n");
    assert!(repo.me(&["init"]).ok());
    let ids = (1..=6).map(|n| repo.edit_as("agent:codex:s1", "a.txt", &text(n))).collect();
    repo.edit_as("human:me", "b.txt", "b2\n");
    (repo, ids)
}

fn history_bytes(run: &Run) -> (u64, u64) {
    let v = run.json();
    (v["bytes_before"].as_u64().unwrap(), v["bytes_after"].as_u64().unwrap())
}

#[test]
fn merging_keeps_every_record_frees_space_and_the_whole_run_still_undoes() {
    let (repo, ids) = repo();
    let records = repo.rows(&[]).len();

    let dry = me(&repo, &["forget", "--merge", "session", "--dry-run", "--json"]);
    assert!(dry.ok(), "{}", dry.err);
    assert_eq!((dry.json()["runs"].as_u64(), dry.json()["versions"].as_u64()), (Some(1), Some(5)), "{}", dry.out);
    assert_eq!(history_bytes(&dry).0, history_bytes(&dry).1, "a dry run changes nothing");

    let done = me(&repo, &["forget", "--merge", "session", "--yes", "--json"]);
    assert!(done.ok(), "{}", done.err);
    let (before, after) = history_bytes(&done);
    assert!(after < before, "space is freed: {before} -> {after}");
    assert_eq!(repo.rows(&[]).len(), records, "every record stays");
    let verify = repo.me(&["doctor", "--verify"]);
    assert!(verify.ok(), "verify passes after a merge: {} {}", verify.out, verify.err);

    // a middle step: who and why still shown; its own diff and undo are gone, with a clear word
    let show = repo.me(&["show", &ids[2]]);
    assert!(show.ok() && show.out.contains("merged"), "{} {}", show.out, show.err);
    let undo_one = repo.me(&["undo", &ids[2]]);
    assert!(!undo_one.ok() && undo_one.err.contains("merged"), "{}", undo_one.err);
    let blame = repo.me(&["blame", "a.txt", "--at", &ids[2]]);
    assert!(!blame.ok() && blame.err.contains("merged"), "{}", blame.err);
    assert!(repo.me(&["blame", "a.txt", "--at", &ids[5]]).ok(), "the run's last step still replays");

    // the whole run goes back to where it started
    let undo = repo.me(&["undo", "--session", "s1"]);
    assert!(undo.ok(), "{} {}", undo.out, undo.err);
    assert_eq!(repo.read("a.txt"), text(0));

    let again = me(&repo, &["forget", "--merge", "session", "--dry-run", "--json"]);
    assert_eq!(again.json()["versions"], 0, "nothing more to merge in that run");
}

#[test]
fn a_merge_leaves_the_newest_month_alone_by_default() {
    let (repo, _) = repo();
    let now = repo.me(&["forget", "--merge", "session", "--dry-run", "--json"]);
    assert!(now.ok(), "{}", now.err);
    assert_eq!(now.json()["versions"], 0, "everything is from today: {}", now.out);
}

#[test]
fn forget_deletes_the_chosen_records_and_their_versions() {
    let (repo, _) = repo();
    let records = repo.rows(&[]).len();
    let done = me(&repo, &["forget", "--actor", "codex", "--yes", "--json"]);
    assert!(done.ok(), "{}", done.err);
    assert_eq!(done.json()["removed"], 6);
    let (before, after) = history_bytes(&done);
    assert!(after < before, "{before} -> {after}");
    assert_eq!(repo.rows(&[]).len(), records - 6);
    assert!(repo.rows(&[]).iter().all(|c| c["actor"]["name"] != "codex"));
    let verify = repo.me(&["doctor", "--verify"]);
    assert!(verify.ok(), "{} {}", verify.out, verify.err);
}

#[test]
fn forget_by_id_and_its_refusals() {
    let (repo, ids) = repo();
    let one = me(&repo, &["forget", &ids[0], "--yes", "--json"]);
    assert!(one.ok(), "{}", one.err);
    assert_eq!(one.json()["removed"], 1);

    let nothing = repo.me(&["forget"]);
    assert_eq!(nothing.code, 2, "says what it needs: {}", nothing.err);
    assert!(nothing.err.contains("--older-than"));
    let unknown = repo.me(&["forget", "01NOPE", "--yes"]);
    assert!(!unknown.ok() && unknown.err.contains("not found"), "{}", unknown.err);
    let agent = repo.run("agent:codex:s1", &["forget", &ids[1], "--yes"]);
    assert!(!agent.ok() && agent.err.contains("agents cannot forget"), "{}", agent.err);
    let no_terminal = repo.me(&["forget", &ids[1]]);
    assert!(!no_terminal.ok() && no_terminal.err.contains("--yes"), "{}", no_terminal.err);
    assert!(repo.rows(&[]).iter().any(|c| c["id"] == ids[1].as_str()), "nothing was deleted without a yes");
}

#[test]
fn history_keep_merges_on_gc_and_bad_values_are_refused() {
    let (repo, _) = repo();
    let bad = repo.me(&["config", "set", "history.keep", "30d:week"]);
    assert!(!bad.ok(), "{}", bad.out);
    assert!(repo.me(&["config", "set", "history.keep", "30d:session,180d:day"]).ok());
    let gc = me(&repo, &["doctor", "--gc", "--json"]);
    assert!(gc.ok(), "{}", gc.err);
    let kept = gc.json()["kept"].as_array().unwrap().clone();
    assert_eq!(kept[0]["what"], "merged by session", "{}", gc.out);
    assert_eq!(kept[0]["versions"], 5);
    assert!(gc.json()["dropped"].as_u64().unwrap() >= 5, "{}", gc.out);
    assert!(repo.me(&["doctor", "--verify"]).ok());
}

#[test]
fn gc_above_starts_a_background_gc_once_a_day() {
    let (repo, _) = repo();
    assert!(repo.me(&["config", "set", "history.gc_above", "1mb"]).ok());
    assert!(repo.me(&["log"]).ok());
    let stamp = repo.data().join("auto-gc");
    assert!(stamp.is_file(), "the size was checked");
    let first = std::fs::metadata(&stamp).unwrap().modified().unwrap();
    assert!(repo.me(&["log"]).ok());
    assert_eq!(std::fs::metadata(&stamp).unwrap().modified().unwrap(), first, "not again the same day");
}

#[test]
fn merging_every_n_steps_and_by_a_time_window() {
    let (repo, ids) = repo();
    // six saves of a.txt: steps 0-2 and 3-5 are two blocks, each keeping its two ends: 4 versions go, the one between the blocks stays
    let every3 = me(&repo, &["forget", "--merge", "3", "--dry-run", "--json"]);
    assert!(every3.ok(), "{}", every3.err);
    assert_eq!((every3.json()["runs"].as_u64(), every3.json()["versions"].as_u64()), (Some(2), Some(4)), "{}", every3.out);
    assert_eq!(every3.json()["merged_by"], "3 steps");
    let text = me(&repo, &["forget", "--merge", "3", "--dry-run"]);
    assert!(text.out.contains("every 3 steps"), "{}", text.out);

    // all six saves are within a minute: one 1h window holds them all
    let window = me(&repo, &["forget", "--merge", "1h", "--yes", "--json"]);
    assert!(window.ok(), "{}", window.err);
    assert_eq!(window.json()["versions"], 5);
    assert!(repo.me(&["doctor", "--verify"]).ok());
    assert!(repo.me(&["undo", &ids[2]]).err.contains("merged"));

    for bad in ["1", "6x", "fortnight"] {
        let refused = me(&repo, &["forget", "--merge", bad, "--dry-run"]);
        assert_eq!(refused.code, 2, "{bad}: {}", refused.err);
    }
    assert!(repo.me(&["config", "set", "history.keep", "7d:100,90d:1d"]).ok());
    assert!(!repo.me(&["config", "set", "history.keep", "7d:1"]).ok());
}

/// notes.txt of 8 lines; step k (1..=6) rewrites line k only, so each step still owns one line; step 4 has a reason.
fn line_steps() -> (Repo, Vec<String>) {
    let repo = Repo::uninitialised("");
    let mut lines: Vec<String> = (1..=8).map(|l| format!("line {l}")).collect();
    repo.write("notes.txt", &(lines.join("\n") + "\n"));
    repo.write("other.txt", "other\n");
    assert!(repo.me(&["init"]).ok());
    let mut ids = Vec::new();
    for k in 1..=6 {
        lines[k - 1] = format!("line {k} edited at step {k}");
        ids.push(repo.edit_as("agent:codex:s1", "notes.txt", &(lines.join("\n") + "\n")));
    }
    assert!(repo.me(&["note", &ids[3], "step four's reason"]).ok());
    repo.edit_as("human:me", "other.txt", "other 2\n");
    (repo, ids)
}

#[test]
fn keep_last_leaves_each_files_newest_records_and_the_rest_says_forgotten() {
    let (repo, ids) = line_steps();
    let dry = me(&repo, &["forget", "--keep-last", "2", "--dry-run", "--json"]);
    assert!(dry.ok(), "{}", dry.err);
    assert_eq!(dry.json()["removed"], 4, "notes.txt keeps 2 of 6, other.txt its only one: {}", dry.out);
    let done = me(&repo, &["forget", "--keep-last", "2", "--yes", "--json"]);
    assert!(done.ok(), "{}", done.err);
    assert_eq!(done.json()["removed"], 4);
    assert_eq!(repo.read("notes.txt").lines().count(), 8, "the file itself is untouched");
    let kept: Vec<String> =
        repo.rows(&["notes.txt"]).iter().filter(|c| c["op"] != "baseline").map(|c| c["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(kept, [ids[5].clone(), ids[4].clone()], "the newest two stay (and the file's baseline, which is never deleted)");
    assert!(repo.me(&["doctor", "--verify"]).ok());

    // lines 1-4 were written by forgotten steps, 5 and 6 by kept ones, 7 and 8 are from before Tracewise
    let blame = repo.me(&["blame", "notes.txt", "--json"]).json();
    let who = |line: usize| blame[line - 1]["change"].as_str().unwrap().to_string();
    assert_eq!((who(1), who(4)), ("forgotten".to_string(), "forgotten".to_string()), "{blame}");
    assert_eq!((who(5), who(6)), (ids[4].clone(), ids[5].clone()));
    assert_eq!(who(8), "baseline");
    assert!(repo.me(&["blame", "notes.txt"]).out.contains("(older history forgotten)"));
    let why = repo.me(&["why", "notes.txt:2"]);
    assert!(why.ok() && why.out.contains("forgotten"), "{} {}", why.out, why.err);
    assert!(repo.me(&["why", "notes.txt:6"]).out.contains(&ids[5]));

    // the kept steps still restore, and a new edit gets a line slot of its own (never a forgotten one)
    assert!(repo.me(&["restore", "notes.txt", "--at", &ids[4]]).ok());
    let mut lines: Vec<String> = repo.read("notes.txt").lines().map(String::from).collect();
    lines[0] = "line 1 edited after the forget".into();
    let new = repo.edit_as("human:me", "notes.txt", &(lines.join("\n") + "\n"));
    let blame = repo.me(&["blame", "notes.txt", "--json"]).json();
    assert_eq!(blame[0]["change"], new.as_str(), "{blame}");
    assert_eq!(blame[1]["change"], "forgotten");
    assert!(repo.me(&["doctor", "--verify"]).ok());

    // a second forget folds into the same forgotten slot
    assert!(me(&repo, &["forget", "--keep-last", "1", "--yes"]).ok());
    let blame = repo.me(&["blame", "notes.txt", "--json"]).json();
    assert_eq!(blame[0]["change"], new.as_str());
    assert_eq!((blame[1]["change"].as_str(), blame[4]["change"].as_str()), (Some("forgotten"), Some("forgotten")), "{blame}");
}

#[test]
fn keep_last_respects_older_than_and_refuses_nonsense() {
    let (repo, _) = line_steps();
    let recent = repo.me(&["forget", "--keep-last", "1", "--older-than", "7d", "--dry-run", "--json"]);
    assert_eq!(recent.json()["removed"], 0, "everything is from today: {}", recent.out);
    let zero = repo.me(&["forget", "--keep-last", "0"]);
    assert_eq!(zero.code, 2, "{}", zero.err);
    assert!(!repo.me(&["forget", "--keep-last", "2", "--merge", "day"]).ok(), "keep-last and merge do not mix");
}

#[test]
fn history_keep_last_n_deletes_on_gc() {
    let (repo, _) = line_steps();
    assert!(!repo.me(&["config", "set", "history.keep", "30d:last0"]).ok());
    assert!(repo.me(&["config", "set", "history.keep", "30d:last3"]).ok());
    let gc = me(&repo, &["doctor", "--gc", "--json"]);
    assert!(gc.ok(), "{}", gc.err);
    assert_eq!(gc.json()["kept"][0]["removed"], 3, "{}", gc.out);
    assert_eq!(repo.rows(&["notes.txt"]).iter().filter(|c| c["op"] != "baseline").count(), 3);
    assert!(repo.me(&["doctor", "--verify"]).ok());
}

#[test]
fn forgetting_history_never_changes_a_file() {
    let (repo, _) = repo();
    let files = || (repo.read("a.txt"), repo.read("b.txt"));
    let start = files();
    let unchanged = |what: &str| {
        assert_eq!(files(), start, "{what}: the files on disk are as they were");
        let scan = repo.me(&["scan", "--json"]);
        assert!(scan.ok(), "{what}: {}", scan.err);
        assert_eq!(scan.json()["changes"].as_array().map(Vec::len), Some(0), "{what}: nothing to record: {}", scan.out);
        let blame: Vec<String> = repo
            .me(&["blame", "a.txt", "--json"])
            .json()
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["text"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(blame.join("\n") + "\n", start.0, "{what}: blame reads the same text");
        assert!(repo.me(&["doctor", "--verify"]).ok(), "{what}: verify");
    };
    for (what, args) in [
        ("merge every 2 steps", &["forget", "--merge", "2", "--yes"][..]),
        ("keep the last 2", &["forget", "--keep-last", "2", "--yes"]),
        ("delete codex's records", &["forget", "--actor", "codex", "--yes"]),
        ("gc", &["doctor", "--gc"]),
    ] {
        let run = me(&repo, args);
        assert!(run.ok(), "{what}: {} {}", run.out, run.err);
        unchanged(what);
    }
    // the version as last seen is still there after gc: the next edit records only the line it changed
    let mut next = start.0.clone();
    next = next.replacen("line 0 of", "line zero of", 1);
    let id = repo.edit_as("human:me", "a.txt", &next);
    let row = repo.rows(&["a.txt"]).into_iter().find(|c| c["id"] == id.as_str()).unwrap();
    let hunks = row["hunks"].as_array().unwrap();
    assert!(
        row["hash_only"] == false && hunks.len() == 1 && hunks[0]["old_lines"].as_u64().unwrap() < 10,
        "a small hunk, not the whole file: {row}"
    );
    assert_eq!(repo.me(&["blame", "a.txt", "--json"]).json()[0]["change"], id.as_str());
}

#[test]
fn the_baseline_stays_whatever_is_chosen() {
    let (repo, _) = repo();
    let baseline = || repo.rows(&[]).iter().filter(|c| c["op"] == "baseline").count();
    assert_eq!(baseline(), 1);
    let run = me(&repo, &["forget", "--older-than", "1d", "--yes", "--json"]);
    assert!(run.ok(), "{}", run.err);
    assert!(run.json()["removed"].as_u64().unwrap() > 0, "{}", run.out);
    assert_eq!(baseline(), 1, "where the history starts is never forgotten");
    assert!(repo.me(&["doctor", "--verify"]).ok());
}

#[cfg(unix)]
#[test]
fn restore_keeps_an_executable_file_executable_and_leaves_no_temporary_file() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::uninitialised("");
    repo.write("run.sh", "#!/bin/sh\necho 1\n");
    let file = repo.dir().join("run.sh");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(repo.me(&["init"]).ok());
    let first = repo.edit_as("human:me", "run.sh", "#!/bin/sh\necho 2\n");
    repo.edit_as("human:me", "run.sh", "#!/bin/sh\necho 3\n");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = repo.me(&["restore", "run.sh", "--at", &first]);
    assert!(run.ok(), "{}", run.err);
    assert_eq!(repo.read("run.sh"), "#!/bin/sh\necho 2\n");
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o755);
    let leftovers: Vec<_> =
        std::fs::read_dir(repo.dir()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}
