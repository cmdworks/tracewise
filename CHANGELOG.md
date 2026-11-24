# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- **cli:** `tracewise init` no longer installs hooks for every agent on the machine: it connects Claude Code and only the agents the project uses (`.cursor`, `.codex`, `.gemini`, `.agents` in it) that are installed, says what it left out, asks once in a terminal when it could do more, and `--agents all|none|a,b` or `config set init.agents` (per project or `--global`) chooses by hand. `tracewise setup` lists the editors and agents it finds (VS Code, Cursor, Windsurf, Zed; Claude Code, Codex, Gemini, Antigravity) and what each still needs, and `tracewise editors vscode [--apply]` installs the VS Code extension from a packaged `.vsix`.
- **cli:** `tracewise mcp --agent <name>`, an MCP server for agents that live in an editor and have no hooks (Cursor, Windsurf, Cline, Roo, Continue, Copilot, Zed): `before_edit` and `after_edit` record the agent's changes as the agent's, exactly, with its reason, and `why`, `blame` and `log` answer in a few lines each. `tracewise agent mcp <editor> [--write]` prints or writes the project's MCP config and a short rules file. An agent that forgets `after_edit` is settled after 30 seconds of quiet, when it starts another task, and when the editor closes the server; files something else recorded meanwhile (and could not attribute) are claimed for the agent with its declared reason (`likely`). `record --json` now says who each change was recorded as, and the VS Code extension does not ask you why about an agent's save.
- **cli:** steps. `tracewise log` numbers every record of the history (`#9` at the end of each line, `step` in `--json`). `undo --steps N` goes back N steps, `undo --redo --steps N` forward, and `undo --to STEP` jumps so the project is as it was after that step; `--dry-run` lists what would happen. Each undo and redo is a step of its own, so back three and forward three adds six steps. Redo records now say which undo they put back.
- **cli:** `undo <change id> --and dependent|same-files|after` takes back a change together with later steps that may have built on it: those that changed the lines it wrote, every later step to its files, or every step after it. `--dry-run` lists what each would take back.
- **vscode, desktop app:** undoing a change offers those choices when they differ (`tracewise.undoScope` sets the VS Code answer in advance; the desktop app remembers the last choice).
- **vscode:** the Timeline shows step numbers (and "↩ undid #7"), with **Step back**, **Step forward** and a **Go to this step** button on each row, each asking first with the list of what would happen.
- **vscode:** fixes for the reason buttons after a save: a button's label (Bug fix, Refactor, New feature) was refused by the length check made for typed reasons, so no reason was stored while "reason saved" was shown; it now stores the label and shows the error if a note is refused. The buttons also appear when something else recorded the save first (another window, a read of the history that caught up on the disk), they show before the refresh instead of after it, and the history is not read while a save waits to be recorded. A **Tracewise: Say why this file changed** command asks again for the file's unexplained changes.
- **vscode:** the lines Tracewise has seen change are marked with a yellowish bar, and hovering one shows (the text at the end of the line is off by default; `tracewise.blame.inlineText` brings it back) who, when and why with links to show the change, add a reason or undo it. After a save, reason buttons (Same as last, Bug fix, Refactor, New feature, Type my own…) appear in the status bar and stay until you answer, click ×, or close the file (`tracewise.askWhySeconds` makes them go away by themselves); they never block the editor. A **Tracewise** view in the activity bar has the desktop app's Timeline, Needs a reason and Status.

## [0.0.1-beta] - 2026-11-23

First public beta of the restarted repository: everything below, plus the desktop app with its menu bar and the Zed and VS Code extensions.

### Changed
- **cli:** fewer commands, one way to do each job (alpha: the old names are gone, not kept as aliases):
  - `redo` → `undo --redo`; `ps` and `background` → `jobs [--stop <id>]`; `prune` → `ignore --prune`; `file` → `status <path>`; `report` → `log --md`; `intent add|list` → `note --before … --why …` and `note --list`
  - `verify`, `gc`, `rebuild`, `adopt-copy` → `doctor --verify`, `--gc`, `--rebuild`, `--adopt-copy`; `push`, `fetch` → `share push`, `share fetch`
  - `daemon`, `strict` (user use), `repos` → `capture daemon …`, `capture sensor …`, `capture repos`
  - the commands that programs call (`hook`, `shell`, `git-wrapper`, `git-hook`, `daemon`, `strict`, `shims`, `git-hooks`, `proc`, `companion`, `lsp`, `commands`, `record`) are hidden from `--help` and listed in docs/internals.md; `--help` lists 23 commands instead of 51
- **cli:** agent skill text, hook and shim messages say `tracewise note --why "…" --before <files>`; run `tracewise agent install <name>` again to refresh an installed skill

### Added
- **cli:** `tracewise capture`: capture presets (`agents`, `balanced`, `full`, and your own in `~/.tracewise/presets.toml`)
- **cli:** `tracewise editors zed`: the Zed task, key and settings, asked for, printed, written or opened
- **lsp, zed, vscode:** ask why after a save (popup buttons, `why.md`, `askWhen`, minimum change size, ignored files), automatic reasons for small changes, and `log` folds runs of minor edits

## [0.4.0] - 2026-11-16

### Added
- **cli:** `tracewise hook --neutral`: the same hook answered as `{api, event, decision, reason, context}` instead of an agent's schema, for a program that nests Tracewise inside its own hook (AutoMemory)
- **cli:** `tracewise companion [--json]`: the companion API version and features
- **cli:** `lock list --json` also carries `agent`, `session` and `expires_in_s` (the record's own fields are unchanged)

### Notes
- A companion program (such as AutoMemory) can now run Tracewise inside its own hook and merge the answer; `tracewise companion --json` tells it the API number (1) it may rely on.

## [0.3.0] - 2026-11-10

### Added
- **desktop:** Offer to install the command line, and ship the app as a disk image
- **cli:** Tw, a short name for tracewise


### Documentation
- Desktop app page
- Fix the install link in the desktop page
- Move the desktop app page to UI.md in the root and link it from the README
- Drop the private-repository install note
- **site:** A searchable, responsive documentation site for GitHub Pages
- **site:** Lowercase URL, docs under /docs, Phosphor icons and a CLI/desktop showcase
- Demo video in the README and an animated terminal on the site
- Link the demo poster to the video (GitHub strips video tags in READMEs)
- Demo video without music (sound effects only)
- **site:** The animated demo leads the home page; README plays the demo as a GIF


### Fixed
- **deps:** Update rusqlite to 0.41 for the bundled SQLite security fix
- **desktop:** The app and disk image now use the Tracewise logo instead of the default icon
- **desktop:** The Tracewise logo in the sidebar and as favicon, a real window title and app metadata


## [0.2.0] - 2026-11-10

### Changed
- License changed to GNU GPL v3 or later: changed versions that are distributed must stay open source under the same license.
- A release is built only from a `vX.Y.Z` tag that is higher than the newest existing release and matches the version in `Cargo.toml`; normal CI does not run on tags.
- Everything is now named Tracewise; the old Trail names are gone (no migration):
  programs `tracewise`, `tracewise-git`, `tracewise-shim`, `tracewise-watchd`, `tracewise-sensor` (the `trail` command is removed);
  `~/.tracewise` instead of `~/.trail`; each project's history in `.git/tracewise` instead of `.git/trail`;
  `.tracewiseconfig` and `.tracewiseignore`; `TRACEWISE_*` environment variables; the launchd job `dev.tracewise.daemon`;
  shared history under `tracewise/device/<device>`.
- `scripts/install.sh` removes an old Trail install first. Histories recorded by Trail stay in `.git/trail` and are not read.

### Fixed
- `uninstall` no longer leaves `SHA256SUMS` behind in the programs folder.

## [0.1.0] - 2026-11-09

First public release, for macOS (Apple silicon and Intel). Builds are not notarized yet.

### Added
- Records every file change in a project with its author (you, Claude Code, Codex, Cursor, Gemini, Antigravity, a script or git), a confidence level and a reason, in a hash-chained history inside `.git`.
- Capture through agent hooks, zsh, bash, fish, PowerShell and nushell hooks, command wrappers (`sed`, `mv`, `cp`, `rm`, `tee`), a git wrapper and git hooks, and a background watcher.
- `log`, `show`, `file`, `blame` (with `--at`), `why`, `diff`, `report`, `pending` and `repos` to see who changed what and why.
- `undo` (one change, or by actor, session, task or command, with `--dry-run`), `redo` and `restore`.
- Optional locks so two agents never edit one file at once; refused edits are recorded.
- `config get/set`, profiles, `.tracewiseignore`, `ignore` and `prune`.
- Opt-in sharing of history between devices, with signed and optionally encrypted batches.
- `verify` to check the history, and `doctor` to check the installation.
- A desktop app (preview) with Timeline, Now, Files, Undo, Projects, Health and Settings.
- A GitHub Action (`ci/report`) that verifies the history and writes a report to the job summary.

[0.1.0]: https://github.com/cmdworks/tracewise/releases/tag/v0.1.0
[0.2.0]: https://github.com/cmdworks/tracewise/releases/tag/v0.2.0
[0.3.0]: https://github.com/cmdworks/tracewise/releases/tag/v0.3.0
[0.4.0]: https://github.com/cmdworks/tracewise/releases/tag/v0.4.0
