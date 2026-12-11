//! Merging history (`tracewise forget --merge`): every record stays, with its who, when, why and line ranges, but the file
//! versions *inside* a run of one file's records are let go. A run is consecutive records of one file by one actor in one
//! group (a task, a session, a day or an hour): its first `before` and last `after` stay, so the run can still be undone or
//! restored as a whole. The record fingerprint covers version ids, not their contents, so `doctor --verify` still passes.
//!
//! Which versions went is kept in the record's `thinned` column (1 byte: 1 before, 2 after, 3 both), and each merge leaves a
//! `merge:<ulid>` row in `chain_meta` saying what was merged and by whom. `doctor --gc` then deletes the versions no record needs.
use super::Database;
use crate::model::Change;
use rusqlite::{params, OptionalExtension, Result};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Which of a record's two versions were let go by a merge.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Thinned {
    pub before: bool,
    pub after: bool,
}

impl Thinned {
    fn from_bits(v: i64) -> Self {
        Thinned { before: v & 1 != 0, after: v & 2 != 0 }
    }

    fn bits(self) -> i64 {
        i64::from(self.before) | i64::from(self.after) << 1
    }
}

/// What groups records into one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// One task (the reason the records were made under); records with no task fall back to their session
    Task,
    Session,
    /// The UTC calendar day
    Day,
    /// The UTC clock hour
    Hour,
    /// Blocks of this many of a file's records, in order: one version is kept every N steps of the file
    Steps(usize),
    /// Windows of this many seconds, counted from 1970-01-01 UTC so their edges are the same on every run
    Window(i64),
}

impl std::str::FromStr for Group {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, String> {
        let s = s.trim();
        let bad =
            || format!("cannot merge by '{s}': use task, session, day, hour, a number of steps (like 100) or a time (like 6h, 2d, 1w)");
        match s {
            "task" => return Ok(Group::Task),
            "session" => return Ok(Group::Session),
            "day" => return Ok(Group::Day),
            "hour" => return Ok(Group::Hour),
            _ => {}
        }
        if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
            return match s.parse::<usize>() {
                Ok(n) if n >= 2 => Ok(Group::Steps(n)),
                _ => Err(format!("cannot merge every {s} steps: use 2 or more")),
            };
        }
        // a time needs its unit: "6" alone is a number of steps
        if !s.ends_with(|c: char| c.is_ascii_alphabetic()) {
            return Err(bad());
        }
        // elsewhere `m` means months; a window is counted in hours, days or weeks only
        if !s.ends_with(['h', 'd', 'w']) {
            return Err(format!("cannot merge per '{s}': a window is hours, days or weeks, like 6h, 2d or 1w"));
        }
        match super::parse_retention_duration(s) {
            Some(d) => Ok(Group::Window(d.num_seconds())),
            None => Err(bad()),
        }
    }
}

impl Group {
    /// How it is written: `task`, `day`, `100 steps`, `6h`.
    pub fn name(self) -> String {
        match self {
            Group::Task => "task".to_string(),
            Group::Session => "session".to_string(),
            Group::Day => "day".to_string(),
            Group::Hour => "hour".to_string(),
            Group::Steps(n) => format!("{n} steps"),
            Group::Window(secs) => match secs {
                s if s % (7 * 86400) == 0 => format!("{}w", s / (7 * 86400)),
                s if s % 86400 == 0 => format!("{}d", s / 86400),
                s => format!("{}h", s / 3600),
            },
        }
    }

    /// How it reads in a sentence: `by task`, `by day`, `every 100 steps`, `per 6h window`.
    pub fn describe(self) -> String {
        match self {
            Group::Steps(n) => format!("every {n} steps"),
            Group::Window(_) => format!("per {} window", self.name()),
            _ => format!("by {}", self.name()),
        }
    }

    /// The run a record belongs to, or `None` when it cannot be grouped (a task merge of a record with no task or session).
    /// `step` is the record's place among its file's records.
    fn key(self, c: &Change, step: usize) -> Option<String> {
        let who = format!("{}:{}", c.actor.kind, c.actor.name.as_deref().unwrap_or(""));
        let part = match self {
            Group::Task => c.intent.clone().or_else(|| c.actor.session.clone().map(|s| format!("session:{s}")))?,
            Group::Session => c.actor.session.clone()?,
            Group::Day => c.time.start.get(..10)?.to_string(),
            Group::Hour => c.time.start.get(..13)?.to_string(),
            Group::Steps(n) => (step / n).to_string(),
            Group::Window(secs) => {
                let t = chrono::DateTime::parse_from_rfc3339(&c.time.start).ok()?.timestamp();
                t.div_euclid(secs).to_string()
            }
        };
        Some(format!("{who}|{part}"))
    }
}

#[derive(Debug, Default, Clone, serde::Serialize, PartialEq, Eq)]
pub struct MergeReport {
    /// Runs found (each keeps its first and last version)
    pub runs: usize,
    /// Records in those runs (all of them stay)
    pub records: usize,
    /// Versions let go
    pub versions: usize,
    /// Versions let go per top folder
    pub folders: BTreeMap<String, usize>,
}

impl Database {
    /// Every record a merge touched, by id.
    pub fn thinned(&self) -> Result<HashMap<String, Thinned>> {
        let mut stmt = self.conn.prepare("SELECT id, thinned FROM changes WHERE thinned != 0")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, Thinned::from_bits(r.get(1)?))))?;
        rows.collect()
    }

    /// What a merge let go of one record's versions.
    pub fn thinned_of(&self, id: &str) -> Result<Thinned> {
        let bits: Option<i64> = self.conn.query_row("SELECT thinned FROM changes WHERE id = ?1", [id], |r| r.get(0)).optional()?;
        Ok(Thinned::from_bits(bits.unwrap_or(0)))
    }

    /// The versions some record still needs: each record's `before` and `after` unless a merge let it go, and the version of
    /// every file as last seen (the next change of it is worked out from that one).
    pub fn needed_versions(&self) -> Result<HashSet<String>> {
        let mut needed = HashSet::new();
        let mut stmt = self.conn.prepare("SELECT thinned, before, after FROM changes")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?)))?;
        for row in rows {
            let (bits, before, after) = row?;
            let t = Thinned::from_bits(bits);
            if let Some(b) = before.filter(|_| !t.before) {
                needed.insert(b);
            }
            if let Some(a) = after.filter(|_| !t.after) {
                needed.insert(a);
            }
        }
        needed.extend(self.strings("SELECT blob FROM files")?);
        Ok(needed)
    }

    /// Lets go of the versions inside runs of records grouped by `group`. Only records for which `eligible` is true take part
    /// (the caller picks by age, path and whether they were pushed). `dry_run` only counts. `actor` and `selector` go into
    /// the audit row.
    pub fn merge_versions(
        &self,
        group: Group,
        eligible: &dyn Fn(&Change) -> bool,
        actor: &str,
        selector: &str,
        dry_run: bool,
    ) -> Result<MergeReport> {
        self.with_write_lock(|| {
            let changes = self.all_changes_in_insert_order()?;
            let already = self.thinned()?;
            let current: HashSet<String> = self.strings("SELECT blob FROM files")?.into_iter().collect();
            let mut by_path: HashMap<&str, Vec<&Change>> = HashMap::new();
            for c in &changes {
                if c.op != "baseline" {
                    by_path.entry(c.path.as_str()).or_default().push(c);
                }
            }
            let can_join =
                |c: &Change| !c.hunks.is_empty() && matches!(c.op.as_str(), "create" | "modify") && c.old_path.is_none() && eligible(c);

            let mut marks: HashMap<&str, Thinned> = HashMap::new();
            let mut report = MergeReport::default();
            let mut dropped: HashSet<&str> = HashSet::new();
            for list in by_path.values() {
                let mut in_run = false;
                for (step, pair) in list.windows(2).enumerate() {
                    let (a, b) = (pair[0], pair[1]);
                    let (key_a, key_b) = (group.key(a, step), group.key(b, step + 1));
                    let linked =
                        can_join(a) && can_join(b) && a.after.is_some() && a.after == b.before && key_a.is_some() && key_a == key_b;
                    // a link an earlier merge already made changes nothing now: it is not counted
                    let was_gone = already.get(&a.id).is_some_and(|t| t.after);
                    if !linked || was_gone {
                        in_run = false;
                        continue;
                    }
                    if !in_run {
                        report.runs += 1;
                        report.records += 1;
                        in_run = true;
                    }
                    report.records += 1;
                    let version = a.after.as_deref().unwrap_or_default();
                    marks.entry(a.id.as_str()).or_default().after = true;
                    marks.entry(b.id.as_str()).or_default().before = true;
                    // the file as it is now stays whatever happens; a version counts once however many records share it
                    if !was_gone && !current.contains(version) && dropped.insert(version) {
                        report.versions += 1;
                        let top = a.path.split('/').next().unwrap_or(&a.path).to_string();
                        *report.folders.entry(top).or_default() += 1;
                    }
                }
            }
            if dry_run || marks.is_empty() {
                return Ok(report);
            }

            let mut mark_row = self.conn.prepare("UPDATE changes SET thinned = ?2 WHERE id = ?1")?;
            for (id, mark) in &marks {
                let old = already.get(*id).copied().unwrap_or_default();
                let both = Thinned { before: mark.before || old.before, after: mark.after || old.after };
                if both != old {
                    mark_row.execute(params![id, both.bits()])?;
                }
            }
            let mut put = self.conn.prepare("INSERT OR REPLACE INTO chain_meta (key, value) VALUES (?1, ?2)")?;
            let audit = serde_json::json!({
                "time": crate::clock::now_text(),
                "actor": actor,
                "selector": selector,
                "group": group.name(),
                "runs": report.runs,
                "records": report.records,
                "versions": report.versions,
            });
            put.execute(params![format!("merge:{}", ulid::Ulid::new()), audit.to_string()])?;
            Ok(report)
        })
    }

    /// The `merge:` audit rows, oldest first, as JSON text.
    pub fn merge_events(&self) -> Result<Vec<String>> {
        self.strings("SELECT value FROM chain_meta WHERE key LIKE 'merge:%' ORDER BY key")
    }
}

/// What to say when a version a command needs was let go by a merge: only the ways back that apply to this record.
pub fn merged_message(change: &Change) -> String {
    let whole = match (change.intent.as_deref(), change.actor.session.as_deref()) {
        (Some(task), _) => format!("undo the whole task with `tracewise undo --intent {task}`, or "),
        (None, Some(session)) => format!("undo the whole session with `tracewise undo --session {session}`, or "),
        (None, None) => String::new(),
    };
    format!(
        "this step of {path} was merged with the steps around it to save space, so its own version is gone; {whole}put the \
         file back as it was at the first or last step of the run (`tracewise log {path}`, then `tracewise restore {path} --at <id>`)",
        path = change.path
    )
}

#[cfg(test)]
#[path = "test_thin.rs"]
mod tests;
