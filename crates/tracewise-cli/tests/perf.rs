//! How Tracewise holds up in a large project with a long history. Too slow for every run, so it is ignored by default:
//!
//!     cargo test --release -p tracewise --test perf -- --ignored --nocapture
//!
//! Each step prints its time; the budgets are what a person would notice (a command that feels instant, a hover that is not late).
//! `TRACEWISE_PERF_FILES` and `TRACEWISE_PERF_ROUNDS` make the project bigger.
mod common;
use common::Repo;
use std::time::{Duration, Instant};

fn env_num(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn timed<T>(label: &str, budget: Duration, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = f();
    let took = start.elapsed();
    println!("{label:<52} {:>8.0} ms   (budget {} ms)", took.as_secs_f64() * 1000.0, budget.as_millis());
    assert!(took <= budget, "{label} took {took:?}, over its budget of {budget:?}");
    out
}

#[test]
#[ignore = "slow: run with --ignored, ideally --release"]
fn a_large_project_with_a_long_history_stays_quick() {
    let files = env_num("TRACEWISE_PERF_FILES", 5_000);
    let rounds = env_num("TRACEWISE_PERF_ROUNDS", 20);
    let per_round = 100.min(files);
    let repo = Repo::uninitialised("");
    for i in 0..files {
        repo.write(&format!("src/m{}/f{i}.rs", i % 50), &format!("// file {i}\nfn f{i}() {{}}\n"));
    }
    let big: String = (0..5_000).map(|l| format!("line {l}\n")).collect();
    repo.write("big.txt", &big);
    println!("\n{files} files, {rounds} rounds of {per_round} edits, one file of 5000 lines");

    timed("init (baseline of every file)", Duration::from_secs(60), || assert!(repo.me(&["init"]).ok()));
    timed(&format!("{rounds} rounds of edits, each found by a scan"), Duration::from_secs(120), || {
        for r in 0..rounds {
            repo.later();
            for k in 0..per_round {
                let i = (r * per_round + k) % files;
                repo.write(&format!("src/m{}/f{i}.rs", i % 50), &format!("// file {i}, round {r}\nfn f{i}() {{ {r} }}\n"));
            }
            let mut lines: Vec<String> = big.lines().map(String::from).collect();
            let at = (r * 97) % lines.len();
            lines[at] = format!("edited in round {r}");
            repo.write("big.txt", &(lines.join("\n") + "\n"));
            assert!(repo.me(&["scan"]).ok());
        }
    });
    let budget = Duration::from_millis(1_500);
    timed("log, nothing changed (the catch-up scan only stats)", budget, || assert!(repo.me(&["log"]).ok()));
    timed("log --json of the whole history", budget, || assert!(repo.rows(&[]).len() > rounds * per_round));
    timed("blame of the 5000-line file", budget, || assert!(repo.me(&["blame", "big.txt"]).ok()));
    timed("blame --json (what the editors ask on hover)", budget, || assert!(repo.me(&["blame", "big.txt", "--json"]).ok()));
    timed("why of one line", budget, || assert!(repo.me(&["why", "big.txt:10"]).ok()));
    timed("record one saved file", budget, || {
        repo.write("src/m1/f1.rs", "// saved by hand\n");
        assert!(repo.me(&["record", "src/m1/f1.rs"]).ok());
    });
    timed("verify the whole history", Duration::from_secs(10), || assert!(repo.me(&["doctor", "--verify"]).ok()));
}
