import { test } from "node:test";
import assert from "node:assert/strict";
import { choicesFor, WhyPrompt, type Choice, type PromptUi } from "../ask.ts";
import type { Timers } from "../save.ts";

function fakeTimers() {
  let now = 0;
  const pending = new Map<number, { at: number; fn: () => void }>();
  let next = 1;
  const timers: Timers = {
    set: (fn, ms) => (pending.set(next, { at: now + ms, fn }), next++),
    clear: (h) => void pending.delete(h as number),
  };
  const advance = (ms: number) => {
    now += ms;
    for (const [id, t] of [...pending]) if (t.at <= now) (pending.delete(id), t.fn());
  };
  return { timers, advance, count: () => pending.size };
}

function fakeUi() {
  const log: string[] = [];
  let pick: ((c: Choice) => void) | undefined;
  let shown: Choice[] = [];
  const ui: PromptUi = {
    show: (title, choices, p) => (log.push(`show ${title}`), (shown = choices), (pick = p)),
    hide: () => void log.push("hide"),
  };
  return { ui, log, choose: (label: string) => pick!(shown.find((c) => c.label.startsWith(label))!), labels: () => shown.map((c) => c.label) };
}

const flush = () => new Promise((r) => setImmediate(r));

test("the buttons: the usual reasons and a way to type, and 'same as last' only once there is a last answer", () => {
  assert.deepEqual(choicesFor().map((c) => c.label), ["Bug fix", "Refactor", "New feature", "Type my own…"]);
  assert.equal(choicesFor("tidy up")[0].label, "Same as last: tidy up");
  assert.equal(choicesFor("tidy up")[0].reason, "tidy up");
});

test("unanswered, the buttons go away by themselves after the set time, and nothing is stored", async () => {
  const { timers, advance } = fakeTimers();
  const { ui, log } = fakeUi();
  const stored: string[] = [];
  new WhyPrompt(ui, () => 3, timers).ask("k", "parser.rs", (r) => void stored.push(r), async () => undefined);
  advance(2999);
  assert.deepEqual(log, ["show parser.rs"]);
  advance(1);
  assert.deepEqual(log, ["show parser.rs", "hide"]);
  await flush();
  assert.deepEqual(stored, []);
});

test("a click stores that reason, takes the buttons away and stops the timer", async () => {
  const { timers, advance, count } = fakeTimers();
  const { ui, log, choose } = fakeUi();
  const stored: string[] = [];
  new WhyPrompt(ui, () => 3, timers).ask("a.ts", "a.ts", (r) => void stored.push(r), async () => undefined);
  choose("Refactor");
  await flush();
  assert.deepEqual(stored, ["Refactor"]);
  assert.equal(count(), 0, "no timer is left running");
  assert.deepEqual(log, ["show a.ts", "hide"]);
  advance(10_000);
  assert.deepEqual(log, ["show a.ts", "hide"], "the timer does not hide twice");
});

test("a new save replaces the question and restarts the time; the last answer is offered next time", async () => {
  const { timers, advance } = fakeTimers();
  const { ui, log, choose, labels } = fakeUi();
  const prompt = new WhyPrompt(ui, () => 3, timers);
  const stored: string[] = [];
  prompt.ask("a.ts", "a.ts", (r) => void stored.push(r), async () => undefined);
  advance(2000);
  prompt.ask("b.ts", "b.ts", (r) => void stored.push(r), async () => undefined);
  advance(2000);
  assert.deepEqual(log, ["show a.ts", "show b.ts"], "the first timer did not hide the second question");
  choose("Bug fix");
  await flush();
  prompt.ask("c.ts", "c.ts", (r) => void stored.push(r), async () => undefined);
  assert.equal(labels()[0], "Same as last: Bug fix");
});

test("'Type my own' asks in a box; an empty or cancelled answer stores nothing", async () => {
  const { timers } = fakeTimers();
  const { ui, choose } = fakeUi();
  const stored: string[] = [];
  const answers = ["  fix the lexer  ", undefined, "   "];
  const prompt = new WhyPrompt(ui, () => 3, timers);
  for (let i = 0; i < 3; i++) {
    prompt.ask("a.ts", "a.ts", (r) => void stored.push(r), async () => answers[i]);
    choose("Type my own");
    await flush();
  }
  assert.deepEqual(stored, ["fix the lexer"]);
});

test("a time shorter than a second is a second", () => {
  const { timers, advance } = fakeTimers();
  const { ui, log } = fakeUi();
  new WhyPrompt(ui, () => 0.2, timers).ask("a.ts", "a.ts", () => {}, async () => undefined);
  advance(999);
  assert.deepEqual(log, ["show a.ts"]);
  advance(1);
  assert.deepEqual(log, ["show a.ts", "hide"]);
});

test("at zero seconds the buttons stay until answered, dismissed, or the file is closed", async () => {
  const { timers, advance, count } = fakeTimers();
  const { ui, log, choose } = fakeUi();
  const prompt = new WhyPrompt(ui, () => 0, timers);
  prompt.ask("a.ts", "a.ts", () => {}, async () => undefined);
  advance(3_600_000);
  assert.deepEqual(log, ["show a.ts"], "no timer hides them");
  assert.equal(count(), 0);
  prompt.dismissFor("b.ts");
  assert.deepEqual(log, ["show a.ts"], "another file closing leaves the question");
  prompt.dismissFor("a.ts");
  assert.deepEqual(log, ["show a.ts", "hide"], "closing its own file takes it away");
  prompt.ask("a.ts", "a.ts", () => {}, async () => undefined);
  prompt.dismiss();
  assert.equal(log.at(-1), "hide");
  prompt.ask("a.ts", "a.ts", () => {}, async () => undefined);
  choose("Bug fix");
  await flush();
  assert.equal(log.at(-1), "hide");
});

test("apply is told whether the reason was typed or came from a button", async () => {
  const { timers } = fakeTimers();
  const { ui, choose } = fakeUi();
  const got: [string, boolean][] = [];
  const prompt = new WhyPrompt(ui, () => 0, timers);
  prompt.ask("a.ts", "a.ts", (r, typed) => void got.push([r, typed]), async () => "rename the helper");
  choose("Refactor");
  await flush();
  prompt.ask("a.ts", "a.ts", (r, typed) => void got.push([r, typed]), async () => "rename the helper");
  choose("Type my own");
  await flush();
  prompt.ask("a.ts", "a.ts", (r, typed) => void got.push([r, typed]), async () => undefined);
  choose("Same as last");
  await flush();
  assert.deepEqual(got, [["Refactor", false], ["rename the helper", true], ["rename the helper", false]]);
});
