#!/usr/bin/env node
// Turns CHANGELOG.md (Keep a Changelog) into JSON for the site's changelog page and feed.
// Usage: node scripts/changelog-json.mjs [out.json]   (default: site/src/data/changelog.json)
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = process.argv[2] ?? join(root, "site/src/data/changelog.json");
const repo = "https://github.com/cmdworks/tracewise";

export function parse(text) {
  const releases = [];
  let release = null;
  let section = null;
  let item = null;
  for (const raw of text.split("\n")) {
    const line = raw.replace(/\s+$/, "");
    let m;
    if ((m = line.match(/^## \[?([^\]\s]+)\]?(?:\s+-\s+(\d{4}-\d{2}-\d{2}))?/))) {
      const version = m[1];
      release = { version, date: m[2] ?? null, unreleased: /^unreleased$/i.test(version), sections: [], summary: "" };
      releases.push(release);
      section = item = null;
    } else if (!release) {
      continue;
    } else if ((m = line.match(/^### (.+)/))) {
      section = { kind: m[1].trim(), items: [] };
      release.sections.push(section);
      item = null;
    } else if ((m = line.match(/^- (.+)/))) {
      if (!section) {
        section = { kind: "Changes", items: [] };
        release.sections.push(section);
      }
      item = { text: m[1], children: [] };
      section.items.push(item);
    } else if ((m = line.match(/^\s+- (.+)/)) && item) {
      item.children.push(m[1]);
    } else if (line && !section && !release.sections.length) {
      release.summary += (release.summary ? " " : "") + line;
    }
  }
  return releases;
}

const releases = parse(readFileSync(join(root, "CHANGELOG.md"), "utf8"))
  .filter((r) => r.sections.length || r.summary)
  .map((r) => ({
    ...r,
    prerelease: /^0\./.test(r.version) || r.version.includes("-"),
    url: r.unreleased ? `${repo}/commits/main` : `${repo}/releases/tag/v${r.version}`,
  }));
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, JSON.stringify({ repository: repo, releases }, null, 2) + "\n");
console.log(`changelog: ${releases.length} releases -> ${out}`);
