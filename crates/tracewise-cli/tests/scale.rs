//! A history of a million steps: how big it gets, how much `forget` gets back, and whether reading stays quick.
//! Far too slow for every run, so it is ignored by default:
//!
//!     cargo test --release -p tracewise --test scale -- --ignored --nocapture
//!
//! `TRACEWISE_SCALE_STEPS` (default 1,000,000) and `TRACEWISE_SCALE_FILES` (default 100) change the size. Each step edits
//! one line of one file and is recorded by the same scan code `tracewise scan` runs, in this process (a new program per
//! step would take hours); actors take turns of 50 edits per file (claude, codex, you) and every 4th step gets a reason. Every
//! 100,000 steps `doctor --gc` packs the versions, as `history.gc_above` would. The reading commands and `forget` run as the
//! real program.
mod common;
use common::{Repo, Run};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tracewise_core::model::{Actor, Intent};
use tracewise_core::scan::ScanOptions;
use tracewise_core::Database;

fn env_num(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn dir_bytes(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_bytes(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn mb(n: u64) -> String {
    format!("{:.1} MB", n as f64 / 1_048_576.0)
}

/// (database incl. its write-ahead log, stored versions)
fn sizes(data: &Path) -> (u64, u64) {
    let db = ["tracewise.db", "tracewise.db-wal"].iter().filter_map(|f| std::fs::metadata(data.join(f)).ok()).map(|m| m.len()).sum();
    (db, dir_bytes(&data.join("objects")))
}

fn report(label: &str, data: &Path, took: f64) {
    let (db, objects) = sizes(data);
    println!("{label:<46} {took:>8.1} s   database {:>10}   versions {:>10}   total {:>10}", mb(db), mb(objects), mb(db + objects));
}

/// As the person, with the clock far ahead (everything counts as old) and no grace for fresh versions.
fn later(repo: &Repo, args: &[&str]) -> Run {
    repo.with("human:me", args, None, &[("TRACEWISE_NOW", "2099-01-01T00:00:00Z"), ("TRACEWISE_GC_GRACE_SECS", "0")])
}

fn timed_run(repo: &Repo, label: &str, args: &[&str]) -> Run {
    let start = Instant::now();
    let run = later(repo, args);
    assert!(run.ok(), "{label}: {} {}", run.out, run.err);
    report(label, &repo.data(), start.elapsed().as_secs_f64());
    run
}

fn read_speed(repo: &Repo, label: &str) {
    let mut parts = Vec::new();
    for args in [
        &["log", "--limit", "50"][..],
        &["blame", "src/f0.py"],
        &["why", "src/f0.py:5"],
        &["status"],
        &["log", "src/f0.py", "--limit", "20"],
    ] {
        let start = Instant::now();
        let run = repo.me(args);
        assert!(run.ok(), "{args:?}: {}", run.err);
        parts.push(format!("{} {:.0} ms", args.join(" "), start.elapsed().as_secs_f64() * 1000.0));
    }
    println!("  reading {label}: {}", parts.join(", "));
}

#[test]
#[ignore = "very slow: run with --ignored --release"]
fn a_million_steps() {
    let steps = env_num("TRACEWISE_SCALE_STEPS", 1_000_000);
    let files = env_num("TRACEWISE_SCALE_FILES", 100);
    let repo = Repo::uninitialised("[durability]\nlevel = \"normal\"\n");
    let mut texts: Vec<Vec<String>> = (0..files).map(|f| (0..100).map(|l| format!("file {f} line {l}")).collect()).collect();
    for (f, text) in texts.iter().enumerate() {
        repo.write(&format!("src/f{f}.py"), &(text.join("\n") + "\n"));
    }
    assert!(repo.me(&["init"]).ok());
    let (work, data) = (repo.dir().to_path_buf(), repo.data());
    println!("\n{steps} steps over {files} files of 100 lines; project {}", work.display());

    let actors = [Actor::agent("claude", "scale-s1"), Actor::agent("codex", "scale-c1"), Actor::parse("human:me").unwrap()];
    let mut db = Database::open(&data.join("tracewise.db")).unwrap();
    let start = Instant::now();
    let mut chunk = Instant::now();
    for i in 1..=steps {
        let f = (i - 1) % files;
        // each visit of a file changes another of its lines
        let line = (((i - 1) / files) * 7) % 100;
        texts[f][line] = format!("file {f} line {line}: step {i}");
        let rel = format!("src/f{f}.py");
        std::fs::write(work.join(&rel), texts[f].join("\n") + "\n").unwrap();
        // a turn is 50 edits of every file by one actor, like one long agent session
        let actor = actors[((i - 1) / (files * 50)) % 3].clone();
        let options =
            ScanOptions { source: "hook".into(), actor: Some(actor.clone()), confidence: Some("exact".into()), ..Default::default() };
        let ids =
            tracewise_core::scan::scan_specific_paths_with_db(&work, &data, "main", "", &options, &[PathBuf::from(&rel)], &mut db).unwrap();
        if i % 4 == 0 {
            if let Some(id) = ids.last() {
                let now = tracewise_core::clock::now_text();
                let intent = Intent {
                    id: format!("scale-{i}"),
                    actor,
                    paths: vec![rel.clone()],
                    why: format!("step {i}: line {line}"),
                    task: None,
                    created: now.clone(),
                    expires: now,
                    kind: "note".into(),
                    ended: 1,
                };
                db.insert_intent(&intent).unwrap();
                db.link_intent_to_change(id, &intent.id).unwrap();
            }
        }
        if i % 100_000 == 0 || i == steps {
            report(
                &format!("{i} steps ({:.0} steps/s)", 100_000f64.min(i as f64) / chunk.elapsed().as_secs_f64()),
                &data,
                start.elapsed().as_secs_f64(),
            );
            drop(db);
            timed_run(&repo, "  doctor --gc", &["doctor", "--gc"]);
            db = Database::open(&data.join("tracewise.db")).unwrap();
            chunk = Instant::now();
        }
    }
    drop(db);
    let records = repo.me(&["status", "--json"]);
    println!("  status: {}", records.out.trim().chars().take(300).collect::<String>());
    read_speed(&repo, "after recording");
    let verify = Instant::now();
    assert!(repo.me(&["doctor", "--verify"]).ok());
    println!("  doctor --verify: {:.1} s", verify.elapsed().as_secs_f64());

    println!("\nmaking it smaller");
    let dry = timed_run(&repo, "forget --merge 100 --dry-run", &["forget", "--merge", "100", "--dry-run", "--json"]);
    println!("  would let go of {} versions in {} runs", dry.json()["versions"], dry.json()["runs"]);
    let m100 = timed_run(&repo, "forget --merge 100 (versions only)", &["forget", "--merge", "100", "--yes", "--json"]);
    println!("  let go of {} versions; every record kept", m100.json()["versions"]);
    read_speed(&repo, "after merging");

    let k100 = timed_run(&repo, "forget --keep-last 100 (real delete)", &["forget", "--keep-last", "100", "--yes", "--json"]);
    println!("  deleted {} records", k100.json()["removed"]);
    read_speed(&repo, "after keeping 100 per file");
    let k5 = timed_run(&repo, "forget --keep-last 5 (real delete)", &["forget", "--keep-last", "5", "--yes", "--json"]);
    println!("  deleted {} records", k5.json()["removed"]);
    timed_run(&repo, "doctor --gc", &["doctor", "--gc"]);
    read_speed(&repo, "after keeping 5 per file");
    let blame = repo.me(&["blame", "src/f0.py"]);
    let forgotten = blame.out.lines().filter(|l| l.contains("forgotten")).count();
    println!("  blame src/f0.py: {forgotten} of {} lines say forgotten", blame.out.lines().count());
    // the files are exactly what the last step left, and Tracewise agrees: nothing new to record
    for (f, text) in texts.iter().enumerate() {
        assert_eq!(repo.read(&format!("src/f{f}.py")), text.join("\n") + "\n", "src/f{f}.py is as the last step left it");
    }
    let scan = repo.me(&["scan", "--json"]);
    assert_eq!(scan.json()["changes"].as_array().map(Vec::len), Some(0), "{}", scan.out);
    println!("  all {files} files are as the last step left them; scan finds nothing to record");
    let verify = Instant::now();
    let v = repo.me(&["doctor", "--verify"]);
    assert!(v.ok(), "{} {}", v.out, v.err);
    println!("  doctor --verify: {:.1} s ({})", verify.elapsed().as_secs_f64(), v.out.trim());

    // recording still works after all of it, at the same speed
    let mut db = Database::open(&data.join("tracewise.db")).unwrap();
    let again = Instant::now();
    for i in 0..1000 {
        let f = i % files;
        texts[f][0] = format!("after the forget {i}");
        let rel = format!("src/f{f}.py");
        std::fs::write(work.join(&rel), texts[f].join("\n") + "\n").unwrap();
        let options = ScanOptions { source: "hook".into(), actor: Some(actors[2].clone()), ..Default::default() };
        tracewise_core::scan::scan_specific_paths_with_db(&work, &data, "main", "", &options, &[PathBuf::from(&rel)], &mut db).unwrap();
    }
    drop(db);
    println!("  1000 more steps after it: {:.0} steps/s", 1000.0 / again.elapsed().as_secs_f64());
    assert!(repo.me(&["doctor", "--verify"]).ok());
}
