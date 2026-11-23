<script setup lang="ts">
import { withBase } from "vitepress";
import TerminalDemo from "./TerminalDemo.vue";
import InstallLine from "./InstallLine.vue";

// Every statement here is taken from the docs; nothing is a measured number or a customer claim.
const things = [
  { icon: "search", title: "Blame and why", text: "Who wrote each line, and the reason they gave.", link: "/docs/commands" },
  { icon: "undo", title: "Undo", text: "Take back one change, or everything an agent did.", link: "/docs/how-it-works" },
  { icon: "desktop", title: "Desktop app", text: "A live timeline and a menu-bar icon.", link: "/docs/desktop-app" },
  { icon: "code", title: "Editors", text: "Blame on every line in VS Code and Zed.", link: "/docs/editors" },
  { icon: "presets", title: "Capture presets", text: "Choose how much it watches.", link: "/docs/configuration" },
];

const presets = [
  { name: "agents", text: "Only what your coding agents do, through their hooks.", cmd: "tracewise capture use agents" },
  { name: "balanced", text: "Agents, plus the commands you run in your terminal.", cmd: "tracewise capture use balanced" },
  { name: "full", text: "Everything that changes a file in the project.", cmd: "tracewise capture use full" },
];

const guides = [
  { title: "Getting started", text: "Install it, run setup, record your first change.", link: "/docs/getting-started" },
  { title: "How it works", text: "What is recorded, where it is kept, and how undo stays safe.", link: "/docs/how-it-works" },
  { title: "Commands", text: "Every command, with its flags and an example.", link: "/docs/commands" },
  { title: "Configuration", text: "Presets, ignored files, and when to ask why.", link: "/docs/configuration" },
  { title: "Sharing", text: "Opt-in sync between machines, signed and optionally encrypted.", link: "/docs/sharing" },
  { title: "Roadmap", text: "What is built, what is next, and what is not planned.", link: "/docs/roadmap" },
];
</script>

<template>
  <div class="landing">
    <!-- hero -->
    <section class="hero">
      <h1>A flight recorder<br />for your code</h1>
      <p class="sub">Who changed every line, when, and why: you, a coding agent, a script or git. Recorded, explained, reversible.</p>
      <div class="cta">
        <a class="btn primary" :href="withBase('/install')">Install</a>
        <a class="btn" :href="withBase('/docs/getting-started')">Get started</a>
      </div>
      <InstallLine class="hero-install" />
      <div class="demo"><TerminalDemo /></div>
    </section>

    <!-- everything you need -->
    <section class="block" aria-labelledby="need">
      <h2 id="need">Everything you need</h2>
      <p class="lead">One history, read from the terminal, a window or your editor.</p>
      <ul class="five">
        <li v-for="t in things" :key="t.title">
          <a :href="withBase(t.link)">
            <img :src="withBase(`/icons/${t.icon}.svg`)" width="28" height="28" alt="" />
            <b>{{ t.title }}</b>
            <span>{{ t.text }}</span>
          </a>
        </li>
      </ul>
    </section>

    <!-- editor: blame -->
    <section class="row">
      <div class="copy">
        <h2>Blame on every line, in your editor</h2>
        <p>The author and the reason sit at the end of each line in VS Code (and Cursor, Windsurf, Antigravity), and in a hover in Zed. Your own saves are recorded as yours and say which editor they came from.</p>
        <a class="btn" :href="withBase('/docs/editors')">Editors guide</a>
      </div>
      <figure class="shot"><img :src="withBase('/screens/editor-vscode.png')" width="1600" height="868" loading="lazy" alt="VS Code showing parser.rs with the author and reason after each line" /></figure>
    </section>

    <!-- editor: ask why -->
    <section class="row flip">
      <div class="copy">
        <h2>One click says why</h2>
        <p>After a save, Tracewise can ask for the reason: a popup with one-click answers, or your own words in a small tab. Small changes get an automatic reason, and you choose when it asks.</p>
        <a class="btn" :href="withBase('/docs/configuration')">When it asks</a>
      </div>
      <figure class="shot"><img :src="withBase('/screens/editor-zed.png')" width="1600" height="868" loading="lazy" alt="Zed with a popup asking why parser.rs changed, with buttons for Bug fix, Refactor and New feature" /></figure>
    </section>

    <!-- app -->
    <section class="row">
      <div class="copy">
        <h2>A live timeline of every change</h2>
        <p>The desktop app shows each change with its author and reason, the diff, and an undo with a preview. A menu-bar icon shows whether Tracewise is recording, and starts or stops the watcher.</p>
        <div class="two">
          <a class="btn primary" :href="withBase('/install#desktop-app')">Get the desktop app</a>
          <a class="btn" :href="withBase('/docs/desktop-app')">Guide</a>
        </div>
      </div>
      <figure class="shot"><img :src="withBase('/screens/app-timeline.png')" width="1920" height="1080" loading="lazy" alt="The Tracewise desktop app: a timeline of changes with who made each one and why" /></figure>
    </section>

    <!-- presets -->
    <section class="block" aria-labelledby="presets">
      <h2 id="presets">You choose how much it watches</h2>
      <p class="lead">Three presets, switched with one command. Your own go in <code>~/.tracewise/presets.toml</code>.</p>
      <ul class="three">
        <li v-for="p in presets" :key="p.name">
          <h3>{{ p.name }}</h3>
          <p>{{ p.text }}</p>
          <code>{{ p.cmd }}</code>
        </li>
      </ul>
    </section>

    <!-- history kept apart -->
    <section class="band">
      <div class="band-text">
        <h2>The history stays next to your project, not in your commits</h2>
        <p>A hash-chained record that <code>tracewise doctor --verify</code> can check, so you can tell if it was altered. It works in folders that are not git repositories, and agents can take locks so two of them never edit the same file at once.</p>
      </div>
      <ul class="works">
        <li><b>Agents</b> Claude Code, Codex, Cursor, Gemini, Antigravity</li>
        <li><b>Editors</b> VS Code, Zed, and any editor through <code>tracewise lsp</code></li>
        <li><b>Also</b> shell and git wrappers for scripts and commands</li>
      </ul>
    </section>

    <!-- guides -->
    <section class="block" aria-labelledby="guides">
      <h2 id="guides">Guides and reference</h2>
      <p class="lead">Everything from the first install to every command.</p>
      <ul class="six">
        <li v-for="g in guides" :key="g.title">
          <a :href="withBase(g.link)">
            <b>{{ g.title }}</b>
            <span>{{ g.text }}</span>
          </a>
        </li>
      </ul>
    </section>

    <!-- open source -->
    <section class="join">
      <h2>Open source, GPL v3 or later</h2>
      <p>Tracewise is built in the open. Read the code, report a problem, or send a change.</p>
      <div class="cta">
        <a class="btn primary" href="https://github.com/cmdworks/tracewise">View on GitHub</a>
        <a class="btn" href="https://github.com/cmdworks/tracewise/issues">Report an issue</a>
        <a class="btn" :href="withBase('/docs/contributing')">Contributing</a>
      </div>
    </section>

    <!-- footer -->
    <footer class="foot">
      <div class="foot-brand">
        <img :src="withBase('/logo.svg')" width="28" height="28" alt="" />
        <b>Tracewise</b>
        <p>Install it with one line, then <code>tracewise init</code> in a project.</p>
      </div>
      <nav aria-label="Footer">
        <div>
          <h3>Use</h3>
          <a :href="withBase('/install')">Install</a>
          <a :href="withBase('/docs/getting-started')">Getting started</a>
          <a :href="withBase('/docs/desktop-app')">Desktop app</a>
          <a :href="withBase('/docs/editors')">Editors</a>
        </div>
        <div>
          <h3>Reference</h3>
          <a :href="withBase('/docs/commands')">Commands</a>
          <a :href="withBase('/docs/configuration')">Configuration</a>
          <a :href="withBase('/docs/sharing')">Sharing</a>
          <a :href="withBase('/docs/json')">JSON output</a>
        </div>
        <div>
          <h3>Project</h3>
          <a :href="withBase('/docs/roadmap')">Roadmap</a>
          <a :href="withBase('/docs/changelog')">Changelog</a>
          <a :href="withBase('/docs/contributing')">Contributing</a>
          <a href="https://github.com/cmdworks/tracewise">GitHub</a>
        </div>
      </nav>
      <p class="legal">Released under the GNU GPL v3 or later. Copyright © 2026 Asmat</p>
    </footer>
  </div>
</template>

<style scoped>
.landing {
  --gap: 96px;
  max-width: 1152px;
  margin: 0 auto;
  padding: 0 24px;
}
h1,
h2,
h3 {
  margin: 0;
  border: 0;
  padding: 0;
}
h1 {
  font-size: clamp(36px, 6vw, 60px);
  line-height: 1.08;
  letter-spacing: -0.025em;
  font-weight: 700;
}
h2 {
  font-size: clamp(24px, 3.4vw, 32px);
  line-height: 1.2;
  letter-spacing: -0.015em;
  font-weight: 650;
}
p {
  margin: 0;
}
code {
  font-size: 0.9em;
}

/* hero */
.hero {
  padding: 72px 0 var(--gap);
  text-align: center;
}
.hero .sub {
  max-width: 56ch;
  margin: 20px auto 0;
  font-size: 18px;
  line-height: 1.6;
  color: var(--vp-c-text-2);
}
.cta {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  justify-content: center;
  margin-top: 28px;
}
.hero-install {
  max-width: 820px;
  margin: 20px auto 0;
}
.hero-install :deep(.note) {
  text-align: center;
}
.demo {
  max-width: 760px;
  margin: 56px auto 0;
  text-align: left;
}

/* shared blocks */
.block {
  padding-bottom: var(--gap);
}
.lead {
  margin-top: 8px;
  max-width: 62ch;
  color: var(--vp-c-text-2);
  line-height: 1.6;
}
.five,
.three,
.six {
  list-style: none;
  margin: 32px 0 0;
  padding: 0;
  display: grid;
  gap: 16px;
}
.five {
  grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
}
.three {
  grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
}
.six {
  grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
}
.five li,
.three li,
.six li {
  margin: 0;
}
.five a,
.six a {
  display: flex;
  flex-direction: column;
  gap: 8px;
  height: 100%;
  padding: 20px;
  border: 1px solid var(--vp-c-divider);
  border-radius: 12px;
  background: var(--vp-c-bg-soft);
  text-decoration: none;
  color: var(--vp-c-text-2);
  line-height: 1.5;
  transition: border-color 0.15s;
}
.five a:hover,
.six a:hover {
  border-color: var(--vp-c-brand-3);
}
.five a:focus-visible,
.six a:focus-visible,
.btn:focus-visible {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: 2px;
}
.five b,
.six b {
  color: var(--vp-c-text-1);
  font-size: 16px;
}
.five img {
  margin-bottom: 4px;
}

/* alternating rows: text on one side, the real screenshot on the other, both centred on the same line */
.row {
  display: grid;
  gap: 32px;
  grid-template-columns: 1fr;
  align-items: center;
  padding-bottom: var(--gap);
}
.row .copy p {
  margin: 12px 0 24px;
  color: var(--vp-c-text-2);
  line-height: 1.65;
  max-width: 48ch;
}
.two {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}
@media (min-width: 900px) {
  .row {
    grid-template-columns: minmax(0, 5fr) minmax(0, 7fr);
    gap: 56px;
  }
  .row.flip {
    grid-template-columns: minmax(0, 7fr) minmax(0, 5fr);
  }
  .row.flip .copy {
    order: 2;
  }
}
.shot {
  margin: 0;
  overflow: hidden;
  border: 1px solid #2a2e38;
  border-radius: 12px;
  background: #14161b;
}
.shot img {
  display: block;
  width: 100%;
  height: auto;
}

/* presets */
.three li {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 20px;
  border: 1px solid var(--vp-c-divider);
  border-radius: 12px;
}
.three h3 {
  font-size: 18px;
  font-family: var(--vp-font-family-mono);
}
.three p {
  color: var(--vp-c-text-2);
  line-height: 1.55;
  flex: 1;
}
.three code {
  display: block;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--vp-c-bg-alt);
  font-size: 12.5px;
  overflow-wrap: anywhere;
}

/* the history band */
.band {
  display: grid;
  gap: 32px;
  padding: 40px 28px;
  margin-bottom: var(--gap);
  border-radius: 16px;
  background: var(--vp-c-bg-soft);
}
.band-text p {
  margin-top: 12px;
  color: var(--vp-c-text-2);
  line-height: 1.65;
  max-width: 60ch;
}
.works {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  gap: 14px;
  align-content: center;
}
.works li {
  display: grid;
  gap: 2px;
  color: var(--vp-c-text-2);
  line-height: 1.5;
}
.works b {
  color: var(--vp-c-text-1);
}
@media (min-width: 900px) {
  .band {
    grid-template-columns: minmax(0, 7fr) minmax(0, 5fr);
    padding: 48px;
    gap: 56px;
  }
}

/* open source */
.join {
  padding: 0 0 var(--gap);
  text-align: center;
}
.join p {
  margin: 12px auto 0;
  max-width: 52ch;
  color: var(--vp-c-text-2);
}

/* buttons */
.btn {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 20px;
  border: 1px solid var(--vp-c-divider);
  border-radius: 10px;
  color: var(--vp-c-text-1);
  font-weight: 600;
  text-decoration: none;
  transition: border-color 0.15s, background 0.15s;
}
.btn:hover {
  border-color: var(--vp-c-brand-3);
}
.btn.primary {
  background: #e06324;
  border-color: #e06324;
  color: #1a0d05;
}
.btn.primary:hover {
  background: #cf5712;
}

/* footer */
.foot {
  display: grid;
  align-items: start;
  gap: 32px;
  padding: 40px 0 32px;
  border-top: 1px solid var(--vp-c-divider);
}
.foot-brand {
  display: grid;
  grid-template-columns: auto 1fr;
  align-items: center;
  gap: 4px 10px;
}
.foot-brand p {
  grid-column: 1 / -1;
  margin-top: 8px;
  color: var(--vp-c-text-3);
  font-size: 14px;
}
.foot nav {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
  gap: 24px;
}
.foot nav div {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.foot h3 {
  margin-bottom: 4px;
  font-size: 13px;
  color: var(--vp-c-text-3);
  font-weight: 600;
}
.foot nav a {
  color: var(--vp-c-text-2);
  text-decoration: none;
  font-size: 14px;
  line-height: 1.8;
}
.foot nav a:hover {
  color: var(--vp-c-brand-1);
}
.legal {
  color: var(--vp-c-text-3);
  font-size: 13px;
}
@media (min-width: 900px) {
  .foot {
    grid-template-columns: minmax(0, 5fr) minmax(0, 7fr);
  }
  .legal {
    grid-column: 1 / -1;
  }
}
@media (prefers-reduced-motion: reduce) {
  .five a,
  .six a,
  .btn {
    transition: none;
  }
}
</style>
