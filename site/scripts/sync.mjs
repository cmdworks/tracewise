// Builds the site's generated content from one place each: the pages in docs/, plus a few root files, and the changelog as JSON.
// Everything it writes is git-ignored and rebuilt every time.
import { copyFileSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const site = join(dirname(fileURLToPath(import.meta.url)), "..");
const root = join(site, "..");
const BASE = process.env.SITE_BASE ?? "/tracewise";
const repo = "https://github.com/cmdworks/tracewise/blob/main/";
const outDocs = join(site, "src/content/docs/docs");

// root files and docs link to each other as files; on the site they are pages
function fixLinks(text) {
  return text.replace(/\]\((?!https?:|#|mailto:)([^)\s]+)\)/g, (_m, target) => {
    const clean = target.replace(/^(\.\.\/|\.\/)+/, "");
    // the README's Install section is the install page, where the one-line install has its own heading
    if (/^README\.md(#|$)/.test(clean)) return `](${BASE}/install/${clean.slice("README.md".length).replace("#install", "#one-command-recommended")})`;
    if (/^(docs\/)?[\w-]+\.md(#|$)/.test(clean) && !/^(ui|editors)\//.test(clean)) {
      const name = clean.replace(/^docs\//, "").replace(/\.md.*/, "");
      const hash = clean.includes("#") ? clean.slice(clean.indexOf("#")) : "";
      const page = { UI: "desktop-app", CONTRIBUTING: "contributing", CHANGELOG: "changelog" }[name] ?? name;
      return page === "changelog" ? `](${BASE}/changelog/${hash})` : `](${BASE}/docs/${page}/${hash})`;
    }
    if (clean === "./changelog" || clean === "changelog") return `](${BASE}/changelog/)`;
    return `](${repo}${clean})`;
  });
}

function page(src, slug, title) {
  let body = readFileSync(join(root, src), "utf8");
  const h = body.match(/^# (.+)\n+/);
  if (h) body = body.slice(h[0].length);
  const heading = (title ?? h?.[1] ?? slug).replace(/"/g, '\\"');
  // HTML-like placeholders such as <agent> or <id> are text in these docs, not tags
  return `---\ntitle: "${heading}"\neditUrl: https://github.com/cmdworks/tracewise/edit/main/${src}\n---\n\n${fixLinks(body)}`;
}

rmSync(outDocs, { recursive: true, force: true });
mkdirSync(outDocs, { recursive: true });
for (const f of readdirSync(join(root, "docs")).filter((f) => f.endsWith(".md"))) {
  writeFileSync(join(outDocs, f.replace(/\.md$/, ".md")), page(`docs/${f}`, f.replace(/\.md$/, "")));
}
writeFileSync(join(outDocs, "desktop-app.md"), page("UI.md", "desktop-app", "Desktop app"));
writeFileSync(join(outDocs, "contributing.md"), page("CONTRIBUTING.md", "contributing"));

// the changelog as data, for the changelog page and the feed
execFileSync("node", [join(root, "scripts/changelog-json.mjs"), join(site, "src/data/changelog.json")], { stdio: "inherit" });

copyFileSync(join(root, "assets/logo.svg"), join(site, "src/assets/logo.svg"));
