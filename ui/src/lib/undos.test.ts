// Run with: pnpm test
import assert from "node:assert/strict";
import { test } from "node:test";
import { recentUndos, scopeChoices, startingScope } from "./undos.ts";

const row = (id: string, op: string, path: string, start: string, over: Record<string, unknown> = {}) =>
  ({ id, op, path, time: { start, end: start }, ...over }) as never;

test("only undo records are listed, newest first, with the change they put back", () => {
  const changes = [
    row("u2", "undo", "b.txt", "2026-01-04", { undoes: ["c2"] }),
    row("c3", "modify", "a.txt", "2026-01-03"),
    row("u1", "undo", "a.txt", "2026-01-02", { undoes: ["c1"] }),
  ];
  const out = recentUndos(changes);
  assert.deepEqual(out.map((e) => [e.undo.id, e.undid]), [["u2", "c2"], ["u1", "c1"]]);
});

test("a later redo of the same file marks the undo as likely redone, an earlier one or another file does not", () => {
  const changes = [
    row("r1", "redo", "a.txt", "2026-01-05"),
    row("u2", "undo", "b.txt", "2026-01-04"),
    row("u1", "undo", "a.txt", "2026-01-03"),
    row("r0", "redo", "a.txt", "2026-01-01"),
  ];
  const byId = Object.fromEntries(recentUndos(changes).map((e) => [e.undo.id, e.likelyRedone]));
  assert.deepEqual(byId, { u2: false, u1: true });
});

test("an undo that does not name its change is still listed, and the list is capped", () => {
  const many = Array.from({ length: 30 }, (_, i) => row(`u${i}`, "undo", `f${i}`, `2026-02-${String(30 - i).padStart(2, "0")}`));
  const out = recentUndos(many, 20);
  assert.equal(out.length, 20);
  assert.equal(out[0].undid, null);
});

test("a redo that names its undo marks exactly that undo as redone, even for the same file", () => {
  const changes = [
    row("r1", "redo", "a.txt", "2026-01-05", { undoes: ["u1"] }),
    row("u2", "undo", "a.txt", "2026-01-04", { undoes: ["c2"] }),
    row("u1", "undo", "a.txt", "2026-01-03", { undoes: ["c1"] }),
  ];
  const byId = Object.fromEntries(recentUndos(changes).map((e) => [e.undo.id, e.likelyRedone]));
  assert.deepEqual(byId, { u2: false, u1: true }, "u2 was not put back, only u1 was");
});

test("one way to undo when nothing later is affected, more when different steps would be taken back", () => {
  const one = [{ action: "undo", step: 3, path: "a.txt" }];
  assert.deepEqual(scopeChoices({ only: one, dependent: one, "same-files": one, after: one }).map((c) => c.scope), ["only"]);
  const dep = [{ action: "undo", step: 5, path: "a.txt" }, ...one];
  const all = [{ action: "undo", step: 6, path: "b.txt" }, ...dep];
  const choices = scopeChoices({ only: one, dependent: dep, "same-files": dep, after: all });
  assert.deepEqual(choices.map((c) => c.scope), ["only", "dependent", "after"]);
  assert.match(choices[1].label, /\(1 more\)/);
});

test("the starting choice follows the remembered scope, and falls back to a smaller one that is offered", () => {
  const one = [{ action: "undo", step: 3, path: "a.txt" }];
  const dep = [{ action: "undo", step: 5, path: "a.txt" }, ...one];
  const choices = scopeChoices({ only: one, dependent: dep, "same-files": dep, after: dep });
  assert.equal(startingScope(choices, "dependent"), "dependent");
  assert.equal(startingScope(choices, "after"), "dependent", "after equals dependent here, so the larger offered one is dependent");
  assert.equal(startingScope(choices, null), "only");
  assert.equal(startingScope(choices, "nonsense"), "only");
});
