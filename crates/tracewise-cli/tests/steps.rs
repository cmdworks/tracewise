//! Steps: `log` numbers the history, `undo --steps N` goes back a step at a time, `undo --redo --steps N` forward, and
//! `undo --to STEP` jumps. Every undo and redo is a step of its own, so the history says exactly what happened.
mod common;
use common::Repo;

const EDITED: &str = "base\nedited\n";

/// a.txt, b.txt and c.txt are edited one after the other by agents: steps 1, 2 and 3.
fn repo() -> Repo {
    let repo = Repo::uninitialised("");
    for f in ["a.txt", "b.txt", "c.txt"] {
        repo.write(f, "base\n");
    }
    assert!(repo.me(&["init"]).ok());
    for f in ["a.txt", "b.txt", "c.txt"] {
        repo.edit_as("agent:codex:s1", f, EDITED);
    }
    repo
}

fn steps_of(repo: &Repo) -> usize {
    repo.rows(&[]).iter().filter(|c| c["op"] != "baseline").count()
}

fn files(repo: &Repo) -> [String; 3] {
    ["a.txt", "b.txt", "c.txt"].map(|f| repo.read(f))
}

#[test]
fn log_numbers_the_steps_in_json_and_at_the_end_of_the_text_line() {
    let repo = repo();
    let rows = repo.rows(&[]);
    let nums: Vec<u64> = rows.iter().filter(|c| c["op"] != "baseline").map(|c| c["step"].as_u64().unwrap()).collect();
    assert_eq!(nums, [3, 2, 1], "newest first, numbered from 1 in the order recorded");
    let text = repo.me(&["log"]);
    let first = text.out.lines().next().unwrap();
    assert!(first.ends_with("#3"), "{first}");
    assert_eq!(first.split(' ').next().unwrap(), rows[0]["id"].as_str().unwrap(), "the id is still the first word");
    // a limit does not renumber: the number is the place in the whole history
    assert_eq!(repo.rows(&["-l", "1"])[0]["step"], 3);
}

#[test]
fn back_two_steps_takes_back_the_two_newest_changes_and_records_two_steps() {
    let repo = repo();
    let dry = repo.me(&["undo", "--steps", "2", "--dry-run"]);
    assert!(dry.ok(), "{}", dry.err);
    assert!(dry.out.contains("would undo #3 c.txt") && dry.out.contains("would undo #2 b.txt"), "{}", dry.out);
    assert_eq!(files(&repo), [EDITED, EDITED, EDITED], "a preview changes nothing");
    assert_eq!(steps_of(&repo), 3);

    let out = repo.me(&["undo", "--steps", "2"]);
    assert!(out.ok(), "{}", out.err);
    assert_eq!(files(&repo), [EDITED, "base\n", "base\n"]);
    assert_eq!(steps_of(&repo), 5, "going back 2 is 2 more steps");
    assert!(out.out.contains("2 steps recorded"), "{}", out.out);
}

#[test]
fn forward_puts_back_the_newest_undos_first_and_each_is_a_step_too() {
    let repo = repo();
    assert!(repo.me(&["undo", "--steps", "3"]).ok());
    assert_eq!(files(&repo), ["base\n", "base\n", "base\n"]);
    assert_eq!(steps_of(&repo), 6);
    let fwd = repo.me(&["undo", "--redo", "--steps", "2"]);
    assert!(fwd.ok(), "{}\n{}", fwd.out, fwd.err);
    // back 3 undid c.txt, b.txt and a.txt in that order; forward puts the newest undo back first: a.txt, then b.txt
    assert_eq!(files(&repo), [EDITED, EDITED, "base\n"], "the two newest undos went forward: a.txt and b.txt");
    assert_eq!(steps_of(&repo), 8, "forward 2 is 2 more");
    // back and forward again and again: the count only grows by what was done
    for _ in 0..3 {
        assert!(repo.me(&["undo", "--steps", "1"]).ok());
        assert!(repo.me(&["undo", "--redo", "--steps", "1"]).ok());
    }
    assert_eq!(steps_of(&repo), 14);
    assert_eq!(files(&repo), [EDITED, EDITED, "base\n"]);
}

#[test]
fn a_jump_makes_the_project_as_it_was_after_that_step_and_back() {
    let repo = repo();
    let jump = repo.me(&["undo", "--to", "1"]);
    assert!(jump.ok(), "{}\n{}", jump.out, jump.err);
    assert_eq!(files(&repo), [EDITED, "base\n", "base\n"], "only step 1 is in force");
    let again = repo.me(&["undo", "--to", "3"]);
    assert!(again.ok(), "{}\n{}", again.out, again.err);
    assert_eq!(files(&repo), [EDITED, EDITED, EDITED], "forward to step 3 puts the undone ones back");
    let nothing = repo.me(&["undo", "--to", "3"]);
    assert!(nothing.out.contains("already there"), "{}", nothing.out);
}

#[test]
fn json_says_what_was_planned_and_done() {
    let repo = repo();
    let dry = repo.me(&["undo", "--steps", "1", "--dry-run", "--json"]);
    let v = dry.json();
    assert_eq!(v["dry_run"], true);
    assert_eq!(v["plan"][0]["action"], "undo");
    assert_eq!(v["plan"][0]["step"], 3);
    assert_eq!(v["plan"][0]["path"], "c.txt");
    let real = repo.me(&["undo", "--steps", "1", "--json"]).json();
    assert_eq!(real["done"].as_array().unwrap().len(), 1);
    assert!(real["failed"].is_null());
}

#[test]
fn nothing_to_do_and_bad_requests_are_said_plainly() {
    let repo = repo();
    let fwd = repo.me(&["undo", "--redo", "--steps", "1"]);
    assert!(fwd.ok() && fwd.out.contains("no undo is waiting"), "{}", fwd.out);
    let past = repo.me(&["undo", "--to", "99"]);
    assert!(!past.ok() && past.err.contains("there is no step 99"), "{}", past.err);
    let mixed = repo.me(&["undo", "--steps", "1", "--actor", "codex"]);
    assert!(!mixed.ok() && mixed.err.contains("stand alone"), "{}", mixed.err);
    assert_eq!(steps_of(&repo), 3, "none of that changed anything");
}

#[test]
fn an_agent_cannot_step_back_another_actors_changes_and_the_run_stops_with_nothing_half_done() {
    let repo = repo();
    // the changes were made by codex; claude may not undo them
    let out = repo.run("agent:claude:s9", &["undo", "--steps", "2"]);
    assert!(!out.ok(), "{}", out.out);
    assert!(out.err.contains("stopped at") && out.err.contains("0 of 2 steps done"), "{}", out.err);
    assert_eq!(files(&repo), [EDITED, EDITED, EDITED]);
}
