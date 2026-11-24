import { test } from "node:test";
import assert from "node:assert/strict";
import { askableChanges, pendingIdsFor, pendingRows, planLines, rowFor, scopeChoices, statusRows, timelineRows, type LogChange } from "../timeline.ts";

const NOW = new Date("2026-11-23T19:10:00Z");
const change = (id: string, over: Partial<LogChange> = {}): LogChange => ({
  id,
  actor: { kind: "agent", name: "claude" },
  op: "modify",
  path: "src/parser.rs",
  time: { start: "2026-11-23T19:05:59Z", end: "2026-11-23T19:05:59Z" },
  why: "handle empty input",
  ...over,
});

test("a row says what changed, who did it, when and why", () => {
  const r = rowFor(change("A"), NOW);
  assert.equal(r.label, "src/parser.rs");
  assert.equal(r.description, "claude · 4m ago · handle empty input");
  assert.equal(r.kind, "agent");
  assert.equal(r.hasReason, true);
  assert.match(r.tooltip, /why: handle empty input/);
});

test("an automatic reason is shown but does not count as one somebody gave", () => {
  const r = rowFor(change("A", { why: "minor edit (3 characters)", why_auto: true }), NOW);
  assert.equal(r.hasReason, false);
  assert.match(r.tooltip, /\(automatic\)/);
  assert.equal(rowFor(change("A", { why: null }), NOW).hasReason, false);
});

test("the timeline keeps the order it was given, drops the baseline and stops at the limit", () => {
  const rows = timelineRows([change("A"), change("B"), change("C", { op: "baseline", path: "." })], NOW, 100);
  assert.deepEqual(rows.map((r) => r.id), ["A", "B"]);
  assert.equal(timelineRows([change("A"), change("B"), change("C")], NOW, 2).length, 2);
});

test("pending changes are rows that ask for a reason", () => {
  const rows = pendingRows([{ id: "P", path: "a.txt", actor: { kind: "human", name: "as" } }]);
  assert.equal(rows[0].description, "as · needs a reason");
  assert.equal(rows[0].kind, "human");
});

test("the status view lists the project, capture mode, changes, watcher and locks", () => {
  const rows = statusRows({ repo: "/Users/as/Developer/test/tw", changes: 3, daemon: "stopped", locks: 0, capture: { mode: "agents", preset: "balanced" } });
  assert.deepEqual(rows.map((r) => `${r.label}: ${r.description}`), ["Project: tw", "Capture: balanced · agents", "Changes recorded: 3", "Watcher: stopped", "Locks: 0"]);
  assert.equal(statusRows({})[1].description, "unknown");
});

test("a row shows its step number, and an undo says which steps it took back", () => {
  const rows = timelineRows(
    [change("U", { op: "undo", step: 4, undoes: ["B"], why: null }), change("B", { step: 2 }), change("A", { step: 1 })],
    NOW,
  );
  assert.match(rows[0].description, /^#4 · claude · ↩ undid #2 · 4m ago$/);
  assert.equal(rows[0].marker, true);
  assert.equal(rows[1].description, "#2 · claude · 4m ago · handle empty input");
  assert.equal(rows[1].marker, false);
  assert.match(rows[0].tooltip, /step 4: undo src\/parser.rs/);
  assert.equal(rowFor(change("X", { op: "redo", undoes: ["nope"] }), NOW).description.includes("↪ redid"), true);
});

test("the confirmation lists what would happen and says when there is more", () => {
  const plan = [
    { action: "undo", step: 5, path: "c.txt" },
    { action: "redo", step: 7, path: "b.txt" },
  ];
  assert.deepEqual(planLines(plan), ["take back #5 c.txt", "put back #7 b.txt"]);
  const many = Array.from({ length: 11 }, (_, i) => ({ action: "undo", step: i + 1, path: "a.txt" }));
  assert.equal(planLines(many).length, 9);
  assert.equal(planLines(many).at(-1), "… and 3 more");
});

test("when nothing later is affected there is one way to undo, so no question to ask", () => {
  const one = [{ action: "undo", step: 3, path: "a.txt" }];
  const choices = scopeChoices({ only: one, dependent: one, "same-files": one, after: one });
  assert.deepEqual(choices.map((c) => c.scope), ["only"]);
  assert.equal(choices[0].label, "Only this step");
});

test("scopes that take back different steps are offered, and one that matches a smaller scope is not", () => {
  const only = [{ action: "undo", step: 1, path: "a.txt" }];
  const dependent = [{ action: "undo", step: 3, path: "a.txt" }, only[0]];
  const sameFiles = [{ action: "undo", step: 4, path: "a.txt" }, ...dependent];
  const after = [{ action: "undo", step: 5, path: "b.txt" }, ...sameFiles];
  const choices = scopeChoices({ only, dependent, "same-files": dependent, after });
  assert.deepEqual(choices.map((c) => c.scope), ["only", "dependent", "after"], "same-files equals dependent here");
  assert.match(choices[1].label, /changed its lines \(1 more\)/);
  assert.equal(choices[2].steps, 4);
  assert.equal(scopeChoices({ only, dependent, "same-files": sameFiles, after }).length, 4);
  assert.deepEqual(scopeChoices({}), []);
});

test("the changes of a saved file that nobody explained are found among the pending ones, recent ones only when asked", () => {
  const actor = { kind: "human", name: "as" };
  const pending = [
    { id: "OLD", path: "src/a.rs", actor, time: { start: "2026-11-24T05:00:00.000Z" } },
    { id: "NEW", path: "src/a.rs", actor, time: { start: "2026-11-24T06:00:05.000Z" } },
    { id: "OTHER", path: "src/b.rs", actor, time: { start: "2026-11-24T06:00:05.000Z" } },
  ];
  assert.deepEqual(pendingIdsFor(pending, "src/a.rs"), ["OLD", "NEW"]);
  assert.deepEqual(pendingIdsFor(pending, "./src/a.rs", Date.parse("2026-11-24T06:00:00.000Z")), ["NEW"]);
  assert.deepEqual(pendingIdsFor(pending, "src/none.rs"), []);
});

test("only changes recorded as a person's are asked about; an agent's, or an older program's silence, are handled right", () => {
  const stats = [
    { id: "H", actor: { kind: "human" } },
    { id: "A", actor: { kind: "agent" } },
    { id: "X", actor: { kind: "ambiguous" } },
  ];
  assert.deepEqual(askableChanges(["H", "A", "X"], stats), ["H"]);
  assert.deepEqual(askableChanges(["H", "A"], undefined), ["H", "A"], "an older tracewise lists no actors: ask, as before");
  assert.deepEqual(askableChanges(["N"], stats), ["N"], "a change the list does not mention is asked about");
});
