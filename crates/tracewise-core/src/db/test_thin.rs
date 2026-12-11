use super::*;
use crate::model::{Actor, Change, GitInfo, Hunk, TimeRange};

/// Record `n` of `path`, from version `v<n>` to `v<n+1>`, by `actor` under `intent`.
fn step(n: usize, path: &str, actor: Actor, intent: Option<&str>) -> Change {
    Change {
        id: format!("id{n:03}"),
        time: TimeRange { start: format!("2026-10-23T10:{n:02}:00.000Z"), end: format!("2026-10-23T10:{n:02}:00.500Z") },
        path: path.to_string(),
        op: if n == 0 { "create" } else { "modify" }.to_string(),
        old_path: None,
        hunks: vec![Hunk { old_start: 1, old_lines: 1, new_start: 1, new_lines: 1 }],
        before: (n > 0).then(|| format!("{path}-v{n}")),
        after: Some(format!("{path}-v{}", n + 1)),
        actor,
        candidates: Vec::new(),
        confidence: "exact".to_string(),
        source: "hook".to_string(),
        command: None,
        intent: intent.map(str::to_string),
        lock_conflict: None,
        device: "dev1".to_string(),
        git: GitInfo { branch: "main".to_string(), head: "commit1".to_string() },
        prev_hash: None,
        undoes: None,
    }
}

fn all(_: &Change) -> bool {
    true
}

#[test]
fn a_task_run_keeps_its_ends_and_every_record() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("tracewise.db")).unwrap();
    for n in 1..=5 {
        db.insert_change(&step(n, "src/a.rs", Actor::agent("codex", "s1"), Some("task1"))).unwrap();
    }
    let preview = db.merge_versions(Group::Task, &all, "me", "test", true).unwrap();
    assert_eq!((preview.runs, preview.records, preview.versions), (1, 5, 4));
    assert!(db.thinned().unwrap().is_empty(), "a dry run marks nothing");

    let report = db.merge_versions(Group::Task, &all, "me", "test", false).unwrap();
    assert_eq!(report, preview);
    assert_eq!(report.folders.get("src"), Some(&4));
    let needed = db.needed_versions().unwrap();
    assert!(needed.contains("src/a.rs-v1") && needed.contains("src/a.rs-v6"), "the run's ends stay: {needed:?}");
    for v in 2..=5 {
        assert!(!needed.contains(&format!("src/a.rs-v{v}")), "v{v} is let go");
    }
    assert_eq!(db.all_changes_in_insert_order().unwrap().len(), 5, "every record stays");
    assert!(db.verify_hash_chain().unwrap().ok);
    assert_eq!(db.merge_events().unwrap().len(), 1);

    let again = db.merge_versions(Group::Task, &all, "me", "test", false).unwrap();
    assert_eq!((again.runs, again.records, again.versions), (0, 0, 0), "nothing more to merge, and nothing counted");
}

#[test]
fn runs_break_at_another_actor_another_task_and_the_current_version() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("tracewise.db")).unwrap();
    let codex = || Actor::agent("codex", "s1");
    db.insert_change(&step(0, "a", codex(), Some("t1"))).unwrap();
    db.insert_change(&step(1, "a", codex(), Some("t1"))).unwrap();
    db.insert_change(&step(2, "a", Actor::parse("human:me").unwrap(), None)).unwrap(); // another actor: v3 and v4 stay
    db.insert_change(&step(3, "a", codex(), Some("t2"))).unwrap();
    db.insert_change(&step(4, "a", codex(), Some("t2"))).unwrap();
    db.set_file(&crate::model::FileRecord { path: "a".into(), blob: "a-v5".into(), size: 1, mtime_ns: 0 }).unwrap();
    let report = db.merge_versions(Group::Task, &all, "me", "test", false).unwrap();
    assert_eq!((report.runs, report.versions), (2, 2), "{report:?}");
    let needed = db.needed_versions().unwrap();
    for v in [2, 3, 5] {
        assert!(needed.contains(&format!("a-v{v}")), "v{v} stays: {needed:?}");
    }
    assert!(!needed.contains("a-v1") && !needed.contains("a-v4"), "inside the two runs: {needed:?}");
}

#[test]
fn records_not_eligible_are_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("tracewise.db")).unwrap();
    for n in 0..4 {
        db.insert_change(&step(n, "a", Actor::agent("codex", "s1"), Some("t1"))).unwrap();
    }
    let old_only = |c: &Change| c.id.as_str() < "id002";
    let report = db.merge_versions(Group::Task, &old_only, "me", "test", false).unwrap();
    assert_eq!(report.versions, 1, "only v2, between the two old records");
    assert!(db.needed_versions().unwrap().contains("a-v3"));
}

#[test]
fn day_and_session_groups() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("tracewise.db")).unwrap();
    for n in 0..3 {
        db.insert_change(&step(n, "a", Actor::parse("human:me").unwrap(), None)).unwrap();
    }
    assert_eq!(db.merge_versions(Group::Task, &all, "me", "t", true).unwrap().versions, 0, "no task, no session: not grouped");
    assert_eq!(db.merge_versions(Group::Day, &all, "me", "t", true).unwrap().versions, 2);
    assert!("week".parse::<Group>().is_err());
}

#[test]
fn pruning_a_merged_record_forgets_its_mark() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("tracewise.db")).unwrap();
    for n in 0..4 {
        db.insert_change(&step(n, "a", Actor::agent("codex", "s1"), Some("t1"))).unwrap();
    }
    db.merge_versions(Group::Task, &all, "me", "t", false).unwrap();
    db.prune_changes(&["id001".to_string()].into_iter().collect(), "me", "t", false, false).unwrap();
    assert!(!db.thinned().unwrap().contains_key("id001"));
    assert!(db.verify_hash_chain().unwrap().ok);
}

#[test]
fn every_n_steps_keeps_a_version_at_each_block_edge() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("tracewise.db")).unwrap();
    for n in 1..=9 {
        db.insert_change(&step(n, "a", Actor::agent("codex", "s1"), Some("t1"))).unwrap();
    }
    // steps 0-2, 3-5, 6-8 of the file: versions v1..v10, the blocks meet at v4 and v7
    let report = db.merge_versions(Group::Steps(3), &all, "me", "t", false).unwrap();
    assert_eq!((report.runs, report.versions), (3, 6), "{report:?}");
    let needed = db.needed_versions().unwrap();
    for v in [1, 4, 7, 10] {
        assert!(needed.contains(&format!("a-v{v}")), "v{v} stays: {needed:?}");
    }
    for v in [2, 3, 5, 6, 8, 9] {
        assert!(!needed.contains(&format!("a-v{v}")), "v{v} goes");
    }
}

#[test]
fn windows_are_cut_at_the_same_edges_every_time() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("tracewise.db")).unwrap();
    // records at 10:01 .. 10:09: one 1h window, but 5-minute windows split them at 10:05
    for n in 1..=9 {
        db.insert_change(&step(n, "a", Actor::agent("codex", "s1"), None)).unwrap();
    }
    assert_eq!(db.merge_versions(Group::Window(3600), &all, "me", "t", true).unwrap().versions, 8);
    let five = db.merge_versions(Group::Window(300), &all, "me", "t", true).unwrap();
    assert_eq!((five.runs, five.versions), (2, 7), "{five:?}");
}

#[test]
fn group_names_parse_both_ways() {
    for (text, group, name) in [
        ("100", Group::Steps(100), "100 steps"),
        ("6h", Group::Window(6 * 3600), "6h"),
        ("2d", Group::Window(2 * 86400), "2d"),
        ("1w", Group::Window(7 * 86400), "1w"),
        ("day", Group::Day, "day"),
    ] {
        assert_eq!(text.parse::<Group>().unwrap(), group);
        assert_eq!(group.name(), name);
    }
    for bad in ["1", "0", "6x", "6", "", "1s", "30m", "1y"] {
        if bad == "6" {
            assert_eq!(bad.parse::<Group>().unwrap(), Group::Steps(6), "a plain number is steps");
            continue;
        }
        assert!(bad.parse::<Group>().is_err(), "{bad} is refused");
    }
}

#[test]
fn marks_kept_as_rows_by_an_earlier_build_move_into_the_column() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("tracewise.db");
    {
        let db = Database::open(&file).unwrap();
        for n in 1..=3 {
            db.insert_change(&step(n, "a.rs", Actor::agent("codex", "s1"), None)).unwrap();
        }
        // as an earlier build left it: no column, a row per merged record
        db.conn
            .execute_batch(
                "ALTER TABLE changes DROP COLUMN thinned;
                 INSERT INTO chain_meta (key, value) VALUES ('thin:id001', 'after'), ('thin:id002', 'both'), ('thin:id003', 'before');",
            )
            .unwrap();
    }
    let db = Database::open(&file).unwrap();
    let t = db.thinned().unwrap();
    assert_eq!(t.len(), 3);
    assert_eq!(
        (t["id001"], t["id002"], t["id003"]),
        (Thinned { before: false, after: true }, Thinned { before: true, after: true }, Thinned { before: true, after: false },)
    );
    assert_eq!(db.thinned_of("id002").unwrap(), Thinned { before: true, after: true });
    assert_eq!(db.strings("SELECT key FROM chain_meta WHERE key LIKE 'thin:%'").unwrap().len(), 0, "the rows are gone");
    let needed = db.needed_versions().unwrap();
    assert!(
        needed.contains("a.rs-v1") && needed.contains("a.rs-v4") && !needed.contains("a.rs-v2") && !needed.contains("a.rs-v3"),
        "{needed:?}"
    );
}
