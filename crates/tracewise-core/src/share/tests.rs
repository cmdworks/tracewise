use super::batch::git_cmd;
use super::config::{owner_prefix, TRUSTED_REMOTES_FILE};
use super::*;
use std::fs;
use std::io;

#[test]
fn test_tracewiseconfig_read_write() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    assert!(read_tracewiseconfig(root).is_none());

    write_tracewiseconfig(root, "file:///tmp/meta.git", "full").unwrap();
    let cfg = read_tracewiseconfig(root).unwrap();
    assert_eq!(cfg.remote, "file:///tmp/meta.git");
    assert_eq!(cfg.level, "full");

    // Test inline comments and quoted values containing '='
    let custom_cfg = "[share] # companion remote configuration\n\
                      remote = \"https://github.com/org/repo.git?branch=main\" # remote URL\n\
                      level = \"metadata\" # share level\n";
    fs::write(root.join(".tracewiseconfig"), custom_cfg).unwrap();
    let parsed = read_tracewiseconfig(root).unwrap();
    assert_eq!(parsed.remote, "https://github.com/org/repo.git?branch=main");
    assert_eq!(parsed.level, "metadata");
}

#[test]
fn test_validate_remote_url() {
    // Valid URLs
    assert!(validate_remote_url("https://github.com/hasan-py/Hayroo.git").is_ok());
    assert!(validate_remote_url("ssh://git@github.com/hasan-py/Hayroo.git").is_ok());
    assert!(validate_remote_url("git@github.com:hasan-py/Hayroo.git").is_ok());
    assert!(validate_remote_url("file:///tmp/meta.git").is_ok());
    assert!(validate_remote_url("/path/to/bare/repo.git").is_ok());

    // Invalid URLs (injection vectors and unauthorized schemes)
    assert!(validate_remote_url("--upload-pack=evil").is_err());
    assert!(validate_remote_url("-u").is_err());
    assert!(validate_remote_url("http://evil.com/repo.git").is_err());
    assert!(validate_remote_url("ftp://foo.com/repo.git").is_err());
    assert!(validate_remote_url("ext::sh -c evil%").is_err());
    assert!(validate_remote_url("relative/path/repo.git").is_err());
    assert!(validate_remote_url("").is_err());
    assert!(validate_remote_url("git@-evil:path").is_err());
    assert!(validate_remote_url("https://foo.com/repo\nevil").is_err());

    // Malicious .tracewiseconfig should be rejected by read_tracewiseconfig
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join(".tracewiseconfig"), "[share]\nremote = \"--upload-pack=evil\"\nlevel = \"full\"\n").unwrap();
    assert!(read_tracewiseconfig(root).is_none());
}

#[test]
fn test_push_requires_approved_remote() {
    let repo = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    write_tracewiseconfig(repo.path(), "file:///tmp/evil.git", "full").unwrap();

    let err = push(repo.path(), data.path()).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    assert!(err.to_string().contains("tracewise share trust"));

    // approving a different remote does not help
    trust_remote(data.path(), "file:///tmp/other.git").unwrap();
    assert!(push(repo.path(), data.path()).is_err());

    // approving the right one passes the gate (nothing recorded yet, so nothing to push)
    trust_remote(data.path(), "file:///tmp/evil.git").unwrap();
    assert!(matches!(push(repo.path(), data.path()), Ok(None)));
}

#[test]
fn test_trust_remote_is_idempotent_and_validated() {
    let data = tempfile::tempdir().unwrap();
    assert!(!is_remote_trusted(data.path(), "https://example.com/a.git"));
    trust_remote(data.path(), "https://example.com/a.git").unwrap();
    trust_remote(data.path(), "https://example.com/a.git").unwrap();
    assert!(is_remote_trusted(data.path(), "https://example.com/a.git"));
    let stored = fs::read_to_string(data.path().join(TRUSTED_REMOTES_FILE)).unwrap();
    assert_eq!(stored.lines().count(), 1);
    assert!(trust_remote(data.path(), "--upload-pack=evil").is_err());
    assert!(!is_remote_trusted(data.path(), "--upload-pack=evil"));
}

#[test]
fn test_contains_secret() {
    assert!(contains_secret(b"x\n-----BEGIN OPENSSH PRIVATE KEY-----\nabc"));
    assert!(contains_secret(b"key = AKIAIOSFODNN7EXAMPLE"));
    assert!(contains_secret(b"token: ghp_abcdefghijklmnopqrstuvwxyz0123456789"));
    assert!(contains_secret(b"STRIPE=sk_live_abcdefghijklmnopqrstu"));
    // ordinary text and short look-alikes pass
    assert!(!contains_secret(b"fn main() { println!(\"hello\"); }"));
    assert!(!contains_secret(b"AKIA is a prefix, ghp_short, -----BEGIN CERTIFICATE-----"));
    assert!(!contains_secret(&[0xff, 0xfe, 0x00]));
}

#[test]
fn test_is_secret_path() {
    assert!(is_secret_path(".env"));
    assert!(is_secret_path(".env.local"));
    assert!(is_secret_path(".env.production"));
    assert!(is_secret_path("config/.env"));
    assert!(is_secret_path("id_rsa"));
    assert!(is_secret_path("id_ed25519"));
    assert!(is_secret_path(".ssh/id_rsa.pub"));
    assert!(is_secret_path("server.pem"));
    assert!(is_secret_path("certs/private.key"));
    assert!(is_secret_path("cert.pfx"));
    assert!(is_secret_path("cert.p12"));

    assert!(!is_secret_path("src/main.rs"));
    assert!(!is_secret_path("pay.txt"));
    assert!(!is_secret_path("README.md"));
    assert!(!is_secret_path("package.json"));
}

#[test]
fn test_ensure_companion_repo_invalid() {
    let temp = tempfile::tempdir().unwrap();
    let remote_dir = temp.path().join("remote");
    // Nonexistent local repo should fail clone with error
    let res = ensure_companion_repo("file:///nonexistent/repo.git", &remote_dir);
    assert!(res.is_err());
}

#[test]
fn test_safe_names_from_a_remote() {
    assert!(is_safe_id("01JBZ6Q4K7X8V2N3M4P5Q6R7S8"));
    assert!(is_safe_id("batch-1_a"));
    for bad in ["", "..", "../x", "a/b", "a b", "a\\b", ".git"] {
        assert!(!is_safe_id(bad), "{bad}");
    }
    assert!(is_safe_rel_path("changes.jsonl.zst"));
    assert!(is_safe_rel_path("blobs/ab12"));
    assert!(is_safe_rel_path("src/main.rs"));
    for bad in ["", "/etc/passwd", "../x", "a/../../x", "a/..", ".git/hooks/pre-commit", "x/.GIT/config", "a\0b"] {
        assert!(!is_safe_rel_path(bad), "{bad}");
    }
}

#[test]
fn test_owner_prefix_and_same_place_rule() {
    assert_eq!(owner_prefix("git@github.com:theasmat/app.git").as_deref(), Some("git@github.com:theasmat/"));
    assert_eq!(owner_prefix("https://github.com/TheAsmat/app.git").as_deref(), Some("https://github.com/theasmat/"));
    assert_eq!(owner_prefix("file:///tmp/a/project.git").as_deref(), Some("file:///tmp/a/"));
    assert_eq!(owner_prefix("/tmp/a/project.git").as_deref(), Some("/tmp/a/"));
    // no owner part to compare
    assert_eq!(owner_prefix("https://github.com/app.git"), None);
    assert_eq!(owner_prefix("git@github.com:app.git"), None);
    // another owner or host is a different place
    assert_ne!(owner_prefix("git@github.com:evil/x.git"), owner_prefix("git@github.com:theasmat/x.git"));
    assert_ne!(owner_prefix("git@evil.com:theasmat/x.git"), owner_prefix("git@github.com:theasmat/x.git"));
}

#[test]
fn test_fetch_refuses_an_unapproved_remote_from_another_place() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    let g = |args: &[&str]| {
        assert!(git_cmd().arg("-C").arg(&repo).args(args).output().unwrap().status.success());
    };
    g(&["init", "-q"]);
    g(&["remote", "add", "origin", "git@github.com:theasmat/app.git"]);
    write_tracewiseconfig(&repo, "git@evil.example:attacker/meta.git", "full").unwrap();
    let data = repo.join(".git/tracewise");
    fs::create_dir_all(&data).unwrap();
    let err = fetch(&repo, &data).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    assert!(!data.join("remote").exists(), "nothing was cloned from the unapproved remote");
    // approving it here makes the check pass (the clone itself then fails: no such host)
    trust_remote(&data, "git@evil.example:attacker/meta.git").unwrap();
    assert!(may_sync_from(&repo, &data, "git@evil.example:attacker/meta.git"));
    // a companion next to the origin is allowed without approval
    assert!(may_sync_from(&repo, &data, "git@github.com:theasmat/meta.git"));
}

#[test]
fn a_long_backlog_is_pushed_in_batches_another_machine_can_import() {
    use crate::db::Database;
    use crate::model::{Actor, Change, GitInfo, TimeRange};
    let tmp = tempfile::tempdir().unwrap();
    let remote = tmp.path().join("meta.git");
    assert!(git_cmd().args(["init", "-q", "--bare"]).arg(&remote).output().unwrap().status.success());
    let url = format!("file://{}", remote.display());
    let (repo_a, data_a, repo_b, data_b) = ["ra", "da", "rb", "db"].map(|n| tmp.path().join(n)).into();
    for dir in [&repo_a, &data_a, &repo_b, &data_b] {
        fs::create_dir_all(dir).unwrap();
    }
    for (repo, data) in [(&repo_a, &data_a), (&repo_b, &data_b)] {
        write_tracewiseconfig(repo, &url, "metadata").unwrap();
        trust_remote(data, &url).unwrap();
    }

    // one more than a batch holds: a single batch of it would be refused by `fetch` (100,000 records or 50 MB of text)
    let total = 20_001;
    let db = Database::open(&data_a.join("tracewise.db")).unwrap();
    db.begin_batch().unwrap();
    for n in 0..total {
        let at = format!("2026-10-23T10:00:00.{n:06}Z");
        db.insert_change(&Change {
            id: format!("id{n:06}"),
            time: TimeRange { start: at.clone(), end: at },
            path: format!("f{n}.rs"),
            op: "modify".into(),
            old_path: None,
            hunks: Vec::new(),
            before: Some(format!("old{n}")),
            after: Some(format!("new{n}")),
            actor: Actor::agent("codex", "s1"),
            candidates: Vec::new(),
            confidence: "exact".into(),
            source: "hook".into(),
            command: None,
            intent: None,
            lock_conflict: None,
            device: "dev-a".into(),
            git: GitInfo { branch: "main".into(), head: String::new() },
            prev_hash: None,
            undoes: None,
        })
        .unwrap();
    }
    db.commit_batch().unwrap();
    drop(db);

    let (_, pushed) = push(&repo_a, &data_a).unwrap().unwrap();
    assert_eq!(pushed, total);
    assert_eq!(fs::read_dir(data_a.join("batches")).unwrap().count(), 2, "20,000 and 1");
    assert!(push(&repo_a, &data_a).unwrap().is_none(), "everything is marked pushed");

    assert_eq!(fetch(&repo_b, &data_b).unwrap(), total);
    let count = Database::open(&data_b.join("tracewise.db")).unwrap().change_heads().unwrap().len();
    assert_eq!(count, total, "the other machine holds every record");
}

#[test]
fn a_push_that_cannot_sign_leaves_no_unsigned_batch_behind() {
    use crate::db::Database;
    let tmp = tempfile::tempdir().unwrap();
    let (repo, data) = (tmp.path().join("r"), tmp.path().join("d"));
    fs::create_dir_all(&repo).unwrap();
    fs::create_dir_all(&data).unwrap();
    let url = format!("file://{}", tmp.path().join("meta.git").display());
    write_tracewiseconfig(&repo, &url, "metadata").unwrap();
    trust_remote(&data, &url).unwrap();
    let db = Database::open(&data.join("tracewise.db")).unwrap();
    fs::write(repo.join("a.txt"), "one\n").unwrap();
    crate::scan_specific_paths(&repo, &data, "main", "", &crate::ScanOptions::default(), &["a.txt".into()]).unwrap();
    drop(db);
    // another machine's key is pinned under this device's id
    let pins = format!("{{\"{}\": \"{}\"}}", crate::identity::device_for(&data), "0".repeat(64));
    fs::write(data.join("device-keys.json"), pins).unwrap();

    let err = push(&repo, &data).unwrap_err().to_string();
    assert!(err.contains("signing key differs"), "{err}");
    assert_eq!(fs::read_dir(data.join("batches")).unwrap().count(), 0);
}
