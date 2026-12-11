use super::*;

#[test]
fn a_packed_project_blob_is_readable_from_any_directory() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("repo");
    fs::create_dir(&repo).unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("/usr/bin/git")
            .args(args)
            .current_dir(&repo)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(out.status.success());
    };
    git(&["init", "-q"]);
    fs::write(repo.join("a.txt"), b"in a pack\n").unwrap();
    git(&["add", "."]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]);
    git(&["repack", "-adq"]);
    let store = BlobStore::new(&repo.join(".git/tracewise"));
    let hash = hash_bytes(b"in a pack\n");
    // stored as a copy of our own, because git may drop its pack ...
    assert_eq!(store.store(b"in a pack\n").unwrap(), hash);
    assert!(store.root().join(&hash[..2]).join(&hash[2..]).is_file());
    // ... and still readable by git when the current directory is no repository
    let mut cmd = store.git_on_objects();
    let out = cmd.args(["cat-file", "-p", &hash]).current_dir(temp.path()).output().unwrap();
    assert_eq!(out.stdout, b"in a pack\n");
}

#[test]
fn test_hash_bytes() {
    let data = b"hello\n";
    let h = hash_bytes(data);
    assert_eq!(h, "ce013625030ba8dba906f756967f9e9ca394464a");
    assert_eq!(h.len(), 40);
}

#[test]
fn test_blob_store_roundtrip() {
    let temp = tempfile::tempdir().unwrap();
    let store = BlobStore::new(temp.path());
    let content = b"hello tracewise blob store\n";
    let hash = store.store(content).unwrap();
    assert_eq!(hash, hash_bytes(content));
    let read_back = store.read(&hash).unwrap();
    assert_eq!(read_back, content);
}

#[test]
fn test_binary_or_large() {
    assert!(is_binary_or_large(b"hello\0world"));
    assert!(!is_binary_or_large(b"hello world\n"));
}

#[test]
fn test_blob_store_gc() {
    let temp = tempfile::tempdir().unwrap();
    let store = BlobStore::new(temp.path());

    // Store multiple versions of a non-trivial document so delta compression dominates index overhead
    let mut hashes = Vec::new();
    let base = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. ".repeat(200);
    for i in 0..20 {
        let data = format!("{base}\nVersion variation {i} with some unique content\n");
        let h = store.store(data.as_bytes()).unwrap();
        hashes.push((h, data));
    }

    let report = store.gc().unwrap();
    assert_eq!(report.packed, 20);
    assert!(
        report.bytes_after <= report.bytes_before,
        "bytes_after ({}) should be <= bytes_before ({})",
        report.bytes_after,
        report.bytes_before
    );

    // Verify all versions still readable after gc
    for (h, expected) in hashes {
        let read_back = store.read(&h).unwrap();
        assert_eq!(read_back, expected.as_bytes());
    }
}

#[test]
fn the_durability_level_is_read_from_the_repository_config() {
    let repo = tempfile::tempdir().unwrap();
    let data = repo.path().join(".git").join("tracewise");
    std::fs::create_dir_all(&data).unwrap();
    assert!(load_durability(&data), "default is full");
    std::fs::write(repo.path().join(".tracewiseconfig"), "[durability]\nlevel = \"normal\"\n").unwrap();
    assert!(!load_durability(&data));
    std::fs::write(repo.path().join(".tracewiseconfig"), "[durability]\nlevel = \"full\"\n").unwrap();
    assert!(load_durability(&data));
    let store = BlobStore::new(&data);
    let hash = store.store(b"hello\n").unwrap();
    assert_eq!(store.read(&hash).unwrap(), b"hello\n", "a blob stored with fsync reads back");
}

#[test]
fn one_flush_covers_everything_marked_before_it() {
    let dir = tempfile::tempdir().unwrap();
    let mark = std::sync::atomic::AtomicBool::new(false);
    assert!(!super::flush_marked(&mark, dir.path()).unwrap(), "nothing marked, nothing flushed");
    mark.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(super::flush_marked(&mark, dir.path()).unwrap(), "marked, so flushed");
    assert!(!super::flush_marked(&mark, dir.path()).unwrap(), "the mark is cleared: one flush per batch");
}

/// A data folder under a separate home, stamped with a work tree that has `.git/objects`.
fn data_dir_outside_the_work_tree() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let wt = temp.path().join("wt");
    fs::create_dir_all(wt.join(".git/objects")).unwrap();
    let data = temp.path().join("home/projects/p");
    crate::identity::repo_id(&data, &wt);
    (temp, wt.canonicalize().unwrap(), data)
}

#[test]
fn a_storage_value_in_the_stamped_work_tree_applies_to_a_data_dir_under_the_home() {
    let (_t, wt, data) = data_dir_outside_the_work_tree();
    // a key no global config sets: the ancestors' lookup also reads the global config
    fs::write(wt.join(".tracewiseconfig"), "[storage]\nonly_in_this_test = \"yes\"\n").unwrap();
    assert_eq!(find_storage_value(&data, "only_in_this_test").as_deref(), Some("yes"));
}

#[test]
fn a_data_dir_under_the_home_uses_the_stamped_work_trees_git_objects() {
    let (_t, wt, data) = data_dir_outside_the_work_tree();
    assert_eq!(BlobStore::new(&data).git_objects_dir(), Some(wt.join(".git/objects").as_path()));
}

#[test]
fn a_work_tree_whose_git_is_a_file_finds_the_real_objects() {
    let t = tempfile::tempdir().unwrap();
    let wt = t.path().join("wt");
    let real = t.path().join("elsewhere.git");
    fs::create_dir_all(real.join("objects")).unwrap();
    fs::create_dir_all(&wt).unwrap();
    fs::write(wt.join(".git"), format!("gitdir: {}\n", real.display())).unwrap();
    let data = t.path().join("home/projects/p");
    crate::identity::repo_id(&data, &wt);
    assert_eq!(BlobStore::new(&data).git_objects_dir(), Some(real.join("objects").as_path()));
}

#[test]
fn a_linked_worktree_finds_the_common_objects() {
    let t = tempfile::tempdir().unwrap();
    let main_git = t.path().join("main/.git");
    let wt_git = main_git.join("worktrees/l");
    fs::create_dir_all(main_git.join("objects")).unwrap();
    fs::create_dir_all(&wt_git).unwrap();
    fs::write(wt_git.join("commondir"), "../..\n").unwrap();
    let wt = t.path().join("l");
    fs::create_dir_all(&wt).unwrap();
    fs::write(wt.join(".git"), format!("gitdir: {}\n", wt_git.display())).unwrap();
    let data = t.path().join("home/projects/p");
    crate::identity::repo_id(&data, &wt);
    let found = BlobStore::new(&data).git_objects_dir().map(|p| p.canonicalize().unwrap());
    assert_eq!(found, Some(main_git.join("objects").canonicalize().unwrap()));
}

#[test]
fn a_stamped_data_folder_reads_config_only_from_its_work_tree() {
    let t = tempfile::tempdir().unwrap();
    let (wt, home) = (t.path().join("wt"), t.path().join("home"));
    fs::create_dir_all(&wt).unwrap();
    let data = home.join("projects/p");
    crate::identity::repo_id(&data, &wt);
    // a config in the home folder above ~/.tracewise/projects/<id> must not apply to the project
    fs::write(t.path().join(".tracewiseconfig"), "[storage]\nmax_file = \"1kb\"\n").unwrap();
    fs::write(home.join(".tracewiseconfig"), "[storage]\nmax_file = \"1kb\"\n").unwrap();
    fs::write(wt.join(".tracewiseconfig"), "[storage]\nmax_file = \"2kb\"\n").unwrap();
    assert_eq!(find_max_file(&data), Some(2048));
}

fn versions(store: &BlobStore, n: usize, tag: &str) -> Vec<(String, Vec<u8>)> {
    (0..n)
        .map(|i| {
            let data = format!("{tag} {i}\n{}", "some text of this file\n".repeat(50)).into_bytes();
            (store.store(&data).unwrap(), data)
        })
        .collect()
}

#[test]
fn gc_keep_deletes_unneeded_versions_loose_and_packed_and_keeps_the_rest() {
    let temp = tempfile::tempdir().unwrap();
    let store = BlobStore::new(temp.path());
    let packed = versions(&store, 6, "packed");
    store.gc().unwrap(); // the first six are in a pack now
    let loose = versions(&store, 6, "loose");
    let all: Vec<&(String, Vec<u8>)> = packed.iter().chain(&loose).collect();
    let needed: HashSet<String> = all.iter().step_by(2).map(|(h, _)| h.clone()).collect();

    let report = store.gc_keep(&needed, std::time::Duration::ZERO).unwrap();
    assert_eq!((report.packed, report.dropped), (6, 6), "{report:?}");
    assert!(report.bytes_after < report.bytes_before);
    for (i, (h, data)) in all.iter().enumerate() {
        if i % 2 == 0 {
            assert_eq!(&store.read(h).unwrap(), data, "a needed version stays readable");
        } else {
            assert_eq!(store.missing(std::slice::from_ref(h)), vec![h.clone()], "an unneeded version is gone");
        }
    }
    assert_eq!(store.pack_indexes().len(), 1, "one pack left");
    assert!(store.loose_objects().is_empty(), "no loose versions left");

    // nothing more to drop: a normal gc
    let again = store.gc_keep(&needed, std::time::Duration::ZERO).unwrap();
    assert_eq!(again.dropped, 0);
}

#[test]
fn gc_keep_never_deletes_a_young_version_a_save_may_still_need() {
    let temp = tempfile::tempdir().unwrap();
    let store = BlobStore::new(temp.path());
    let young = versions(&store, 3, "young");
    let report = store.gc_keep(&HashSet::new(), std::time::Duration::from_secs(3600)).unwrap();
    assert_eq!(report.dropped, 0);
    for (h, data) in &young {
        assert_eq!(&store.read(h).unwrap(), data);
    }
}

#[test]
fn storing_a_version_again_makes_it_young() {
    let temp = tempfile::tempdir().unwrap();
    let store = BlobStore::new(temp.path());
    let (h, data) = versions(&store, 1, "again").remove(0);
    let file = store.blob_path(&h);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    fs::File::options().append(true).open(&file).unwrap().set_modified(old).unwrap();
    store.store(&data).unwrap();
    let report = store.gc_keep(&HashSet::new(), std::time::Duration::from_secs(3600)).unwrap();
    assert_eq!(report.dropped, 0, "a save found it a moment ago");
    assert_eq!(store.read(&h).unwrap(), data);
}

#[test]
fn a_packed_version_reads_back_from_a_folder_whose_name_has_a_colon() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("p");
    fs::create_dir(&repo).unwrap();
    assert!(std::process::Command::new("/usr/bin/git").args(["init", "-q"]).current_dir(&repo).status().unwrap().success());
    // a project's data folder in Tracewise's home: "<name>:<id>"
    let store = BlobStore::with_git_objects(temp.path().join("tw1:abc").join("objects"), Some(repo.join(".git").join("objects")));
    let (h, data) = versions(&store, 1, "colon").remove(0);
    store.gc().unwrap();
    assert_eq!(store.read(&h).unwrap(), data);
    assert!(store.missing(std::slice::from_ref(&h)).is_empty());
}

#[test]
fn a_packed_version_reads_back_in_a_project_without_git() {
    let temp = tempfile::tempdir().unwrap();
    let store = BlobStore::with_git_objects(temp.path().join("data").join("objects"), None);
    let (h, data) = versions(&store, 1, "nogit").remove(0);
    store.gc().unwrap();
    // git runs in the store's folder, outside any repository, as in a project without git
    assert_eq!(store.read(&h).unwrap(), data);
    assert!(store.missing(std::slice::from_ref(&h)).is_empty());
}

#[test]
fn a_version_git_also_has_is_still_here_after_git_deletes_it() {
    let temp = tempfile::tempdir().unwrap();
    let git_objects = temp.path().join("git-objects");
    // what `git add` leaves behind for content that is never committed
    let in_git = BlobStore::with_git_objects(git_objects.clone(), None);
    let hash = in_git.store(b"staged, then replaced\n").unwrap();

    let ours = BlobStore::with_git_objects(temp.path().join("ours"), Some(git_objects.clone()));
    assert_eq!(ours.store(b"staged, then replaced\n").unwrap(), hash);
    fs::remove_dir_all(&git_objects).unwrap(); // `git gc --prune`
    assert_eq!(ours.read(&hash).unwrap(), b"staged, then replaced\n");
}

#[test]
fn versions_only_git_holds_are_copied_before_git_can_delete_them() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("/usr/bin/git").args(args).current_dir(repo).output().unwrap();
        assert!(out.status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    // one loose, one in a pack, one binary, one that git never had
    fs::write(repo.join("packed.txt"), b"in a pack\n").unwrap();
    fs::write(repo.join("binary.bin"), b"a\0b").unwrap();
    git(&["add", "."]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]);
    git(&["repack", "-adq"]);
    fs::write(repo.join("loose.txt"), b"loose\n").unwrap();
    git(&["add", "."]);
    let store = BlobStore::new(&repo.join(".git/tracewise"));
    let needed: HashSet<String> = [&b"in a pack\n"[..], b"loose\n", b"a\0b", b"never in git\n"].iter().map(|d| hash_bytes(d)).collect();

    assert_eq!(store.copy_from_git(&needed).unwrap(), 2);
    assert_eq!(store.copy_from_git(&needed).unwrap(), 0, "nothing left to copy");
    fs::remove_dir_all(repo.join(".git/objects")).unwrap();
    assert_eq!(store.read(&hash_bytes(b"in a pack\n")).unwrap(), b"in a pack\n");
    assert_eq!(store.read(&hash_bytes(b"loose\n")).unwrap(), b"loose\n");
}
