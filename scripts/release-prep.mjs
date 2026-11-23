#!/usr/bin/env node
// Prepares a release: moves "Unreleased" in CHANGELOG.md under the new version and today's date, and sets the version
// everywhere it is written. It does not commit or tag. Usage: node scripts/release-prep.mjs 0.0.2-beta
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const version = process.argv[2];
if (!version || !/^\d+\.\d+\.\d+(-[\w.]+)?$/.test(version)) {
  console.error("usage: release-prep.mjs <version>   e.g. 0.0.2-beta");
  process.exit(2);
}
const read = (f) => readFileSync(join(root, f), "utf8");
const write = (f, s) => writeFileSync(join(root, f), s);

// the changelog
const log = read("CHANGELOG.md");
const m = log.match(/## \[Unreleased\]\n([\s\S]*?)(?=\n## \[)/);
if (!m || !m[1].trim()) {
  console.error("CHANGELOG.md has nothing under [Unreleased]: write what changed first");
  process.exit(1);
}
if (log.includes(`## [${version}]`)) {
  console.error(`CHANGELOG.md already has ${version}`);
  process.exit(1);
}
const date = new Date().toISOString().slice(0, 10);
write("CHANGELOG.md", log.replace("## [Unreleased]", `## [Unreleased]\n\n## [${version}] - ${date}`));

// the versions: the workspace, the platform crate, the desktop app
const set = (file, pattern, replacement) => {
  const s = read(file);
  if (!pattern.test(s)) throw new Error(`no version found in ${file}`);
  write(file, s.replace(pattern, replacement));
};
set("Cargo.toml", /^version = "[^"]+"/m, `version = "${version}"`);
set("crates/tracewise-platform/Cargo.toml", /^version = "[^"]+"/m, `version = "${version}"`);
set("ui/src-tauri/Cargo.toml", /^version = "[^"]+"/m, `version = "${version}"`);
set("ui/src-tauri/tauri.conf.json", /"version": "[^"]+"/, `"version": "${version}"`);
set("ui/package.json", /"version": "[^"]+"/, `"version": "${version}"`);
console.log(`prepared ${version} (${date}). Next: cargo update --workspace, review, commit, tag v${version}.`);
