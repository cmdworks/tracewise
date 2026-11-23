import { test } from "node:test";
import assert from "node:assert/strict";
import { commandLink, hoverCard, markKind, marksFor } from "../marks.ts";
import type { BlameRow } from "../format.ts";

const ID = "01M84WSZR8CSKDNF1YJ7G757ZG";
const NOW = new Date("2026-11-23T19:10:00Z");
const row = (line: number, change: string, kind: string, why: string | null = null, name: string | null = "claude"): BlameRow => ({
  line,
  text: "x",
  change,
  actor: { kind, name },
  time: "2026-11-23T19:05:59Z",
  why,
});

test("agents, people and everything else get their own mark kind", () => {
  assert.equal(markKind({ kind: "agent", name: "claude" }), "agent");
  assert.equal(markKind({ kind: "human", name: "as" }), "human");
  assert.equal(markKind({ kind: "ambiguous" }), "other");
  assert.equal(markKind({ kind: "baseline" }), "other");
});

test("a stretch of lines one change wrote is one mark, and lines from before Tracewise have none", () => {
  const rows = [row(1, "baseline", "baseline"), row(2, ID, "agent"), row(3, ID, "agent"), row(4, "baseline", "baseline"), row(5, "OTHER", "human", null, "as")];
  assert.deepEqual(marksFor(rows), [
    { kind: "agent", start: 1, end: 2 },
    { kind: "human", start: 4, end: 4 },
  ]);
});

test("the hover says who, when and why, and offers the three actions", () => {
  const text = hoverCard(row(2, ID, "agent", "handle empty input"), 2, NOW);
  assert.match(text, /\*\*claude\*\* · 4m ago · 2 lines/);
  assert.match(text, /handle empty input/);
  for (const c of ["tracewise.showChangeById", "tracewise.addReasonTo", "tracewise.undoById"]) assert.ok(text.includes(`command:${c}?`), c);
  assert.ok(text.includes(encodeURIComponent(JSON.stringify([ID]))), "the change id is the argument");
  assert.match(text, /\[Change the reason\]/);
});

test("a line with no reason offers to add one, and a hover without a real change id has no links", () => {
  assert.match(hoverCard(row(2, ID, "agent", null), 1, NOW), /_no reason given_[\s\S]*\[Add a reason\]/);
  assert.ok(!hoverCard(row(2, "baseline", "baseline"), 1, NOW).includes("command:"));
});

test("a link carries the id as a JSON argument list", () => {
  assert.equal(commandLink("tracewise.undoById", ID), `command:tracewise.undoById?${encodeURIComponent(`["${ID}"]`)}`);
});
