//! an agent cannot switch a shim off by setting `TRACEWISE_SHIM_DEPTH` itself.
//! a shimmed command that fails half way still has its real changes recorded and keeps its own exit status.
mod common;
use common::Repo;

#[test]
fn a_caller_set_loop_guard_does_not_skip_recording() {
    let repo = Repo::uninitialised("");
    repo.write("f.txt", "alpha\n");
    assert!(repo.me(&["init"]).ok());

    // `tracewise` started as `sed`, with the guard set by its caller (this test, not Tracewise)
    let out = repo.as_program("sed", &["-i", "", "s/alpha/beta/", "f.txt"], &[("TRACEWISE_SHIM_DEPTH", "1")]);
    assert!(out.ok(), "{}", out.err);
    assert_eq!(repo.read("f.txt"), "beta\n");

    let rows = repo.rows(&["f.txt"]);
    assert!(rows.iter().any(|c| c["source"] == "shim" && c["op"] == "modify"), "the edit is recorded by the shim: {rows:?}");
}

#[test]
fn a_shim_command_that_fails_midway_records_what_it_really_changed() {
    let repo = Repo::uninitialised("");
    repo.write("a.txt", "a\n");
    repo.write("b.txt", "b\n");
    assert!(repo.me(&["init"]).ok());

    let out = repo.as_program("rm", &["a.txt", "missing.txt", "b.txt"], &[]);
    assert_eq!(out.code, 1, "rm's own failure is kept");
    assert!(out.err.contains("missing.txt"));
    let mut deleted: Vec<String> =
        repo.rows(&[]).iter().filter(|c| c["op"] == "delete").map(|c| c["path"].as_str().unwrap().to_string()).collect();
    deleted.sort();
    assert_eq!(deleted, ["a.txt", "b.txt"]);
}

/// An agent's own lock does not refuse the shell edit its hook just allowed, also when the process chain gives no session id;
/// another agent's lock still does.
#[test]
fn an_agents_own_lock_lets_its_shell_edit_through() {
    let repo = Repo::uninitialised("[profile]\ncoordination = true\n");
    repo.write("x.txt", "one\n");
    assert!(repo.me(&["init"]).ok());
    let edit = r#"{"agent":"claude","session":"s1","paths":["x.txt"]}"#;
    assert_eq!(repo.with("agent:claude:s1", &["hook", "pre-edit"], Some(edit), &[]).json()["decision"], "allow");

    let sed = |to: &str, actor: &str| repo.as_program("sed", &["-i", "", &format!("s/.*/{to}/"), "x.txt"], &[("TRACEWISE_ACTOR", actor)]);
    let own = sed("two", "agent:claude");
    assert!(own.ok(), "{}", own.err);
    assert_eq!(repo.read("x.txt"), "two\n");
    let other = sed("three", "agent:codex");
    assert!(!other.ok() && other.err.contains("held by claude"), "{}", other.err);
    assert_eq!(repo.read("x.txt"), "two\n");
}
