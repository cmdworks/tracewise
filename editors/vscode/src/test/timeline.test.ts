import { test } from "node:test";
import assert from "node:assert/strict";
import { pendingRows, rowFor, statusRows, timelineRows, type LogChange } from "../timeline.ts";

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
