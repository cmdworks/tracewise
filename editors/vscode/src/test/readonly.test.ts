import { test } from "node:test";
import assert from "node:assert/strict";
import { Pages, pagePath } from "../readonly.ts";

test("a page path keeps the title in one piece and ends in the language's extension", () => {
  assert.equal(pagePath("index.html · copilot · ECFZAD", "diff"), "/index.html · copilot · ECFZAD.diff");
  assert.equal(pagePath("src/a.rs line 3 · why", "json"), "/src∕a.rs line 3 · why.json", "a slash would make folders");
});

test("pages keep the newest texts and say so when one is gone", () => {
  const pages = new Pages(2);
  pages.put("/a.diff", "A");
  pages.put("/b.diff", "B");
  pages.put("/a.diff", "A2");
  pages.put("/c.diff", "C");
  assert.equal(pages.get("/a.diff"), "A2", "putting a page again makes it new");
  assert.equal(pages.get("/c.diff"), "C");
  assert.match(pages.get("/b.diff"), /gone/);
});
