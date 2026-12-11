use super::*;
use crate::model::Change;
use crate::share::batch::{self, copy_remote_batches};
use std::path::PathBuf;

fn write_zst(path: &Path, text: &str) {
    fs::write(path, zstd::encode_all(text.as_bytes(), 1).unwrap()).unwrap();
}

#[test]
fn a_batch_file_over_the_limits_is_refused_before_it_fills_memory() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("changes.jsonl.zst");

    // 50 MB of text that compresses to a few KB (a decompression bomb)
    write_zst(&p, &"\n".repeat(51 * 1024 * 1024));
    let err = read_records::<Change>(&p).unwrap_err().to_string();
    assert!(err.contains("50 MB"), "{err}");

    // too many records
    write_zst(&p, &"{}\n".repeat(100_001));
    assert!(read_records::<serde_json::Value>(&p).unwrap_err().to_string().contains("too many"));

    // one huge record
    write_zst(&p, &format!("\"{}\"\n", "x".repeat(2 * 1024 * 1024)));
    assert!(read_records::<serde_json::Value>(&p).unwrap_err().to_string().contains("1 MB"));

    // a normal file still reads, and a missing one is empty
    write_zst(&p, "{\"a\":1}\n{\"a\":2}\n");
    assert_eq!(read_records::<serde_json::Value>(&p).unwrap().len(), 2);
    assert!(read_records::<serde_json::Value>(&dir.path().join("none.zst")).unwrap().is_empty());
}

fn remote_with_batch(root: &Path, id: &str) -> PathBuf {
    let remote = root.join("remote.git");
    let work = root.join("work");
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("batch.json"), format!(r#"{{"id":"{id}","device":"d","from":"a","to":"b","format":1,"level":"x"}}"#)).unwrap();
    fs::write(work.join("changes.jsonl.zst"), b"data").unwrap();
    let git = |args: &[&str]| {
        let out = batch::git_cmd()
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .arg(format!("--git-dir={}", remote.display()))
            .arg(format!("--work-tree={}", work.display()))
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    batch::git_cmd().args(["init", "-q", "--bare", remote.to_str().unwrap()]).output().unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "b"]);
    git(&["branch", "-m", "tracewise/device/d"]);
    remote
}

#[test]
fn a_crash_leftover_staging_folder_is_replaced_and_never_imported() {
    let d = tempfile::tempdir().unwrap();
    let remote = remote_with_batch(d.path(), "B1");
    let data = d.path().join("data");
    let stale = data.join("batches/.incoming-B1");
    fs::create_dir_all(&stale).unwrap();
    fs::write(stale.join("junk"), b"half written").unwrap();

    copy_remote_batches(&remote, &data).unwrap();
    assert!(!stale.exists(), "the staging folder is gone after the rename");
    assert_eq!(fs::read(data.join("batches/B1/changes.jsonl.zst")).unwrap(), b"data");
    assert!(!data.join("batches/B1/junk").exists(), "nothing from the old half copy");

    // a second run skips a batch that is already complete
    copy_remote_batches(&remote, &data).unwrap();
    assert!(data.join("batches/B1/batch.json").is_file());
}

fn record(id: &str, start: &str, path: &str, before: &str, after: &str) -> Change {
    Change {
        id: id.into(),
        time: crate::model::TimeRange { start: start.into(), end: start.into() },
        path: path.into(),
        op: "modify".into(),
        old_path: None,
        hunks: Vec::new(),
        before: Some(before.into()),
        after: Some(after.into()),
        actor: crate::model::Actor::agent("codex", "s1"),
        candidates: Vec::new(),
        confidence: "exact".into(),
        source: "hook".into(),
        command: None,
        intent: None,
        lock_conflict: None,
        device: "dev".into(),
        git: crate::model::GitInfo { branch: "main".into(), head: String::new() },
        prev_hash: None,
        undoes: None,
    }
}

fn batch_of(dir: &Path, name: &str, changes: &[Change]) -> PathBuf {
    let b = dir.join(name);
    fs::create_dir_all(&b).unwrap();
    let lines: String = changes.iter().map(|c| serde_json::to_string(c).unwrap() + "\n").collect();
    write_zst(&b.join("changes.jsonl.zst"), &lines);
    b
}

#[test]
fn a_batch_made_earlier_does_not_take_the_file_back_to_an_older_version() {
    let d = tempfile::tempdir().unwrap();
    let mut db = Database::open(&d.path().join("tracewise.db")).unwrap();
    let blobs = BlobStore::new(d.path());
    // device A's batch covers 10:00-12:00, device B's one edit at 11:00 falls inside it, and A's is imported first
    let a = batch_of(
        d.path(),
        "a",
        &[record("A1", "2026-10-23T10:00:00.000Z", "f.rs", "v0", "v1"), record("A2", "2026-10-23T12:00:00.000Z", "f.rs", "v1", "v3")],
    );
    let b = batch_of(d.path(), "b", &[record("B1", "2026-10-23T11:00:00.000Z", "f.rs", "v1", "v2")]);
    for dir in [&a, &b] {
        db.begin_batch().unwrap();
        import_batch_dir(dir, &mut db, &blobs, d.path()).unwrap();
        db.commit_batch().unwrap();
    }
    assert!(db.get_change("B1").unwrap().is_some(), "the record itself is kept");
    assert_eq!(db.get_file("f.rs").unwrap().unwrap().blob, "v3", "the file is as its newest record left it");
}

#[test]
fn newer_means_later_time_then_greater_id() {
    let d = tempfile::tempdir().unwrap();
    let db = Database::open(&d.path().join("tracewise.db")).unwrap();
    db.insert_change(&record("M2", "2026-10-23T10:00:00.000Z", "f.rs", "v1", "v2")).unwrap();
    assert!(db.has_newer_change_of_path("f.rs", "2026-10-23T09:00:00.000Z", "M1").unwrap());
    assert!(db.has_newer_change_of_path("f.rs", "2026-10-23T10:00:00.000Z", "M1").unwrap(), "same time: the greater id is newer");
    assert!(!db.has_newer_change_of_path("f.rs", "2026-10-23T10:00:00.000Z", "M2").unwrap());
    assert!(!db.has_newer_change_of_path("f.rs", "2026-10-23T11:00:00.000Z", "M1").unwrap());
    assert!(!db.has_newer_change_of_path("other.rs", "2026-10-23T09:00:00.000Z", "M1").unwrap());
}

#[test]
fn a_second_fetch_asks_only_about_commits_after_the_last_one() {
    let d = tempfile::tempdir().unwrap();
    let remote = remote_with_batch(d.path(), "B1");
    let data = d.path().join("data");
    copy_remote_batches(&remote, &data).unwrap();
    assert!(data.join("fetched-refs.json").is_file());

    // a second batch on the same device branch
    let work = d.path().join("work");
    fs::write(work.join("batch.json"), r#"{"id":"B2","device":"d","from":"b","to":"c","format":1,"level":"x"}"#).unwrap();
    let git = |args: &[&str]| {
        let out = batch::git_cmd()
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .arg(format!("--git-dir={}", remote.display()))
            .arg(format!("--work-tree={}", work.display()))
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "b2"]);
    copy_remote_batches(&remote, &data).unwrap();
    assert!(data.join("batches/B2/batch.json").is_file(), "the new commit is picked up");

    // the folder of batches emptied: everything is copied again
    fs::remove_dir_all(data.join("batches")).unwrap();
    fs::create_dir_all(data.join("batches")).unwrap();
    copy_remote_batches(&remote, &data).unwrap();
    assert!(data.join("batches/B1/batch.json").is_file() && data.join("batches/B2/batch.json").is_file());
}
