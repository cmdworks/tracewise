//! Steps: the history as a numbered list, and what stepping back, forward or jumping to a step means.
//!
//! A step is one record of the history: a change, an undo or a redo. They are numbered in the order they were recorded, from 1
//! (the baseline is not a step). Going back never removes anything: it records new steps, one per change taken back, and going
//! forward records one per undo put back. So `back 3` then `forward 3` adds six steps, and the history says exactly what happened.
//!
//! This module is plain data in and out: it decides *which* records to undo or redo; the command line does the file work.

use crate::model::Change;
use std::collections::HashMap;

/// What a step is. A change is what a person, an agent or a script did to a file; an undo and a redo reverse earlier steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Change,
    Undo,
    Redo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// 1-based, in the order recorded. For display: ids, not numbers, are what scripts and links keep.
    pub n: usize,
    pub id: String,
    pub kind: Kind,
    pub path: String,
    /// The steps this one reverses (an undo's targets; a redo reverses the undo it puts back).
    pub reverses: Vec<String>,
    /// Whether this step is in force now: a change that was not taken back, an undo that was not put back again, and so on.
    pub in_force: bool,
}

/// What to do to move the project from one place in its history to another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Take back this change (records an undo step).
    Undo(String),
    /// Put back what this undo step removed (records a redo step).
    Redo(String),
}

fn kind_of(c: &Change) -> Kind {
    match c.op.as_str() {
        "undo" => Kind::Undo,
        "redo" => Kind::Redo,
        _ => Kind::Change,
    }
}

/// The numbered steps, oldest first, with what is in force. `changes` may come in any order and may include the baseline.
pub fn steps(changes: &[Change]) -> Vec<Step> {
    let mut sorted: Vec<&Change> = changes.iter().filter(|c| c.op != "baseline").collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let mut out: Vec<Step> = Vec::with_capacity(sorted.len());
    let mut at: HashMap<String, usize> = HashMap::new();
    for (i, c) in sorted.iter().enumerate() {
        let reverses = c.undoes.clone().unwrap_or_default();
        // a step reverses the steps it names that are still in force; reversing an undo or a redo reinstates what that one reversed
        for target in &reverses {
            let Some(&t) = at.get(target) else { continue };
            if !out[t].in_force {
                continue;
            }
            out[t].in_force = false;
            for x in out[t].reverses.clone() {
                if let Some(&xi) = at.get(&x) {
                    out[xi].in_force = true;
                }
            }
        }
        at.insert(c.id.clone(), i);
        out.push(Step { n: i + 1, id: c.id.clone(), kind: kind_of(c), path: c.path.clone(), reverses, in_force: true });
    }
    out
}

/// Step number of each change id, for showing next to `log` rows.
pub fn numbering(changes: &[Change]) -> HashMap<String, usize> {
    steps(changes).into_iter().map(|s| (s.id, s.n)).collect()
}

/// The changes to take back to go back `n` steps: the newest `n` changes that are in force, newest first.
pub fn plan_back(steps: &[Step], n: usize) -> Vec<Action> {
    steps.iter().rev().filter(|s| s.kind == Kind::Change && s.in_force).take(n).map(|s| Action::Undo(s.id.clone())).collect()
}

/// The undos to put back to go forward `n` steps: the newest `n` undo steps still in force, newest first.
pub fn plan_forward(steps: &[Step], n: usize) -> Vec<Action> {
    steps.iter().rev().filter(|s| s.kind == Kind::Undo && s.in_force).take(n).map(|s| Action::Redo(s.id.clone())).collect()
}

/// The actions that make the project as it was after step `target`: every change after it taken back (newest first), then every
/// change up to it that is taken back now put back (oldest first). `Err` says why it cannot be planned.
pub fn plan_to(steps: &[Step], target: usize) -> Result<Vec<Action>, String> {
    if target > steps.len() {
        return Err(format!("there is no step {target}: the history has {} steps", steps.len()));
    }
    let mut actions: Vec<Action> = steps
        .iter()
        .rev()
        .filter(|s| s.kind == Kind::Change && s.n > target && s.in_force)
        .map(|s| Action::Undo(s.id.clone()))
        .collect();
    let mut redo: Vec<String> = Vec::new();
    for s in steps.iter().filter(|s| s.kind == Kind::Change && s.n <= target && !s.in_force) {
        // the undo step in force that took it back
        let holder = steps.iter().rev().find(|u| u.kind == Kind::Undo && u.in_force && u.reverses.contains(&s.id));
        match holder {
            Some(u) if !redo.contains(&u.id) => redo.push(u.id.clone()),
            Some(_) => {}
            None => return Err(format!("step {} was taken back in a way that cannot be put back by step number; use its id", s.n)),
        }
    }
    redo.sort();
    actions.extend(redo.into_iter().map(Action::Redo));
    Ok(actions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Actor, GitInfo, TimeRange};

    fn change(id: &str, op: &str, undoes: &[&str]) -> Change {
        Change {
            id: id.to_string(),
            time: TimeRange { start: "2026-01-01T00:00:00.000Z".into(), end: "2026-01-01T00:00:00.000Z".into() },
            path: "a.txt".into(),
            op: op.to_string(),
            old_path: None,
            hunks: vec![],
            before: None,
            after: None,
            actor: Actor { kind: "human".into(), name: Some("you".into()), session: None },
            candidates: vec![],
            confidence: "exact".into(),
            source: "test".into(),
            command: None,
            intent: None,
            lock_conflict: None,
            device: "d".into(),
            git: GitInfo { branch: String::new(), head: String::new() },
            prev_hash: None,
            undoes: if undoes.is_empty() { None } else { Some(undoes.iter().map(|s| s.to_string()).collect()) },
        }
    }

    /// Records the history `plan` asks for, as the command line would: one undo or redo step per action.
    fn apply(history: &mut Vec<Change>, plan: &[Action]) {
        for action in plan {
            let id = format!("S{:04}", history.len() + 1);
            match action {
                Action::Undo(c) => history.push(change(&id, "undo", &[c])),
                Action::Redo(u) => history.push(change(&id, "redo", &[u])),
            }
        }
    }

    fn live(history: &[Change]) -> Vec<usize> {
        steps(history).iter().filter(|s| s.kind == Kind::Change && s.in_force).map(|s| s.n).collect()
    }

    fn five() -> Vec<Change> {
        (1..=5).map(|i| change(&format!("S{i:04}"), "modify", &[])).collect()
    }

    #[test]
    fn steps_are_numbered_in_the_order_recorded_and_the_baseline_is_not_one() {
        let mut h = vec![change("S0003", "modify", &[]), change("S0000", "baseline", &[]), change("S0001", "create", &[])];
        h.reverse();
        let s = steps(&h);
        assert_eq!(s.iter().map(|s| (s.n, s.id.as_str())).collect::<Vec<_>>(), [(1, "S0001"), (2, "S0003")]);
        assert_eq!(numbering(&h)["S0003"], 2);
    }

    #[test]
    fn going_back_three_steps_records_three_new_steps_and_going_forward_three_more() {
        let mut h = five();
        { let p = plan_back(&steps(&h), 3); apply(&mut h, &p); }
        assert_eq!(h.len(), 8, "back 3 is 3 more steps");
        assert_eq!(live(&h), [1, 2]);
        { let p = plan_forward(&steps(&h), 3); apply(&mut h, &p); }
        assert_eq!(h.len(), 11, "forward 3 is 3 more");
        assert_eq!(live(&h), [1, 2, 3, 4, 5], "everything is back");
    }

    #[test]
    fn back_takes_the_newest_changes_first_and_forward_the_newest_undos_first() {
        let h = five();
        assert_eq!(plan_back(&steps(&h), 2), [Action::Undo("S0005".into()), Action::Undo("S0004".into())]);
        let mut h = h;
        { let p = plan_back(&steps(&h), 2); apply(&mut h, &p); }
        // the undos are steps 6 (of S0005) and 7 (of S0004): the newest, step 7, goes forward first
        assert_eq!(plan_forward(&steps(&h), 1), [Action::Redo("S0007".into())]);
    }

    #[test]
    fn nothing_to_go_back_or_forward_is_an_empty_plan() {
        assert!(plan_back(&[], 3).is_empty());
        assert!(plan_forward(&steps(&five()), 3).is_empty());
        let mut h = five();
        { let p = plan_back(&steps(&h), 9); apply(&mut h, &p); }
        assert_eq!(live(&h), Vec::<usize>::new(), "asking for more than there is takes back all of it");
    }

    #[test]
    fn a_jump_makes_the_project_as_it_was_after_that_step_and_can_be_jumped_back() {
        let mut h = five();
        { let p = plan_to(&steps(&h), 2).unwrap(); apply(&mut h, &p); }
        assert_eq!(live(&h), [1, 2]);
        { let p = plan_to(&steps(&h), 4).unwrap(); apply(&mut h, &p); }
        assert_eq!(live(&h), [1, 2, 3, 4], "forward to step 4: 1 to 4 are in force");
        { let p = plan_to(&steps(&h), 5).unwrap(); apply(&mut h, &p); }
        assert_eq!(live(&h), [1, 2, 3, 4, 5]);
        assert!(plan_to(&steps(&h), 5).unwrap().is_empty(), "already there");
        assert!(plan_to(&steps(&h), 99).is_err());
    }

    #[test]
    fn a_jump_to_zero_takes_everything_back() {
        let mut h = five();
        { let p = plan_to(&steps(&h), 0).unwrap(); apply(&mut h, &p); }
        assert_eq!(live(&h), Vec::<usize>::new());
    }

    #[test]
    fn an_undo_of_an_undo_chain_keeps_the_count_honest() {
        // back, forward, back, forward, back, forward: six more steps, the same files in the end
        let mut h = five();
        for _ in 0..3 {
            { let p = plan_back(&steps(&h), 1); apply(&mut h, &p); }
            { let p = plan_forward(&steps(&h), 1); apply(&mut h, &p); }
        }
        assert_eq!(h.len(), 11);
        assert_eq!(live(&h), [1, 2, 3, 4, 5]);
    }

    #[test]
    fn n_steps_back_then_n_forward_always_returns_to_where_it_began() {
        // a small deterministic generator: any mix of changes, backs, forwards and jumps keeps the invariant
        let mut seed = 0x2545F4914F6CDD1Du64;
        let mut next = move |m: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % m
        };
        for _ in 0..200 {
            let mut h = five();
            for _ in 0..12 {
                let s = steps(&h);
                match next(4) {
                    0 => {
                        let p = plan_back(&s, 1 + next(3) as usize);
                        apply(&mut h, &p);
                    }
                    1 => {
                        let p = plan_forward(&s, 1 + next(3) as usize);
                        apply(&mut h, &p);
                    }
                    2 => {
                        let target = next(s.len() as u64 + 1) as usize;
                        if let Ok(p) = plan_to(&s, target) {
                            apply(&mut h, &p);
                            let want: Vec<usize> = s.iter().filter(|x| x.kind == Kind::Change && x.n <= target).map(|x| x.n).collect();
                            assert_eq!(live(&h), want, "a jump to {target}");
                        }
                    }
                    _ => {
                        let id = format!("S{:04}", h.len() + 1);
                        h.push(change(&id, "modify", &[]));
                    }
                }
            }
            let before = live(&h);
            let n = 1 + next(4) as usize;
            { let p = plan_back(&steps(&h), n); apply(&mut h, &p); }
            let taken = before.len() - live(&h).len();
            { let p = plan_forward(&steps(&h), taken); apply(&mut h, &p); }
            assert_eq!(live(&h), before, "{taken} back then {taken} forward");
        }
    }
}
