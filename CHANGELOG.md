# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- **app:** the release disk image carries the command line, so installing it from the app needs no download.
- **app:** the timeline shows agent names and "new/edited/deleted" instead of letters, and warns when the watcher is off with a button to start it; Now shows only agents in use; plainer words on Health and Undo.
- **cli:** the first `log`, `show`, `blame`, `why`, `diff`, `pending` or `note` in a project that has no history starts it (the same as `tracewise init`) and then runs, so nobody has to know to run `init` first. `undo`, `restore`, `forget` and `--json` never start a project as a side effect.
- **cli:** `tracewise setup` asks nothing: the recommended watching and start-at-login are the defaults, and `--preset ask` brings the menu back. `scripts/install.sh --login` defaults to yes.
- **cli:** bare `tracewise` shows the help (it was an error outside a project); a mistyped command names the one meant (`lgo` → `log`).
- **cli:** `log` shows times as `5m ago` on a terminal; piped output and `--json` keep the exact timestamp.
- **cli:** `agent install` records the files it wrote as Tracewise's own work with a reason, so they are not left as unexplained changes; `note --last` asks first when it would reach more than 50 changes.
- **cli:** `doctor` reports a terminal opened before `setup` as a warning, not a failure; `init` says "Now recording this project" in plain words.
- **cli:** `tracewise forget` makes the history smaller. It deletes the records you choose (change ids, `--path`, `--older-than`, `--actor`, `--intent`, `--session`, `--command`), or with `--merge task|session|day|hour`, `--merge 100` (a version every 100 steps of a file) or `--merge 6h|2d|1w` (windows of that length) keeps every record and lets go of the file versions inside each run of one file's records by one actor (a task's 40 saves keep 40 steps in `log`, `blame` and `why`, and 2 versions). A merged run still undoes and restores as a whole; a step inside it says it was merged instead of failing. `doctor --verify` passes after both. It asks first (`--yes` without a terminal), has `--dry-run` and `--backup`, shows the size before and after, leaves records not yet pushed alone, and refuses agents.
- **cli:** `tracewise forget --keep-last N` keeps only each file's newest N records (with `--older-than`, everything newer too); `history.keep` takes `lastN` (`180d:last5`). Lines last written by a deleted record show as `(older history forgotten)` in blame, why, the editors and MCP instead of pointing at a record that is gone. Deleting records now also removes the reasons nobody uses any more and folds their line slots into one.
- **cli:** `doctor --gc` now deletes the versions no record needs (before, records removed by `ignore --prune` kept their versions on disk for good). The kept versions go into one new pack that is read back before anything is deleted, and a version written in the last hour is never deleted. `history.keep` (e.g. `30d:task,180d:day`) merges older history each time gc runs, and `history.gc_above` (e.g. `500mb`) runs gc in the background at most once a day past that size.
- **cli:** `tracewise init` no longer installs hooks for every agent on the machine: it connects Claude Code and only the agents the project uses (`.cursor`, `.codex`, `.gemini`, `.agents` in it) that are installed, says what it left out, asks once in a terminal when it could do more, and `--agents all|none|a,b` or `config set init.agents` (per project or `--global`) chooses by hand. `tracewise setup` lists the editors and agents it finds (VS Code, Cursor, Windsurf, Zed; Claude Code, Codex, Gemini, Antigravity) and what each still needs, and `tracewise editors vscode [--apply]` installs the VS Code extension from a packaged `.vsix`.
- **release:** every release carries the VS Code `.vsix` and the Zed extension (`tracewise-zed-<version>.tar.gz`, packaged with Zed's own extension tool), each with a `.sha256`. `tracewise setup` installs them where it finds VS Code or Zed without the extension, `tracewise editors vscode|zed --apply` does it on demand, and `--no-editors` skips it. A file next to the program is used before anything is downloaded; a download that fails its checksum is never kept; a dev extension in Zed is never replaced.
- **zed:** the extension downloads the command line from the newest GitHub release when `tracewise` is not on the PATH (checked against its `.sha256`, kept in the extension's folder, an earlier copy used offline), and gives Zed's agent Tracewise's MCP server with no setup (`tracewise mcp --agent zed`). It declares one capability, `download_file` for `github.com/cmdworks/tracewise`, and nothing else.
- **mcp:** a server started outside the project (as Zed does) finds it from the first absolute path a call names; `initialize` returns instructions telling the agent to call `before_edit` and `after_edit`.
- **tests:** saves, history reads and an MCP agent racing on one project (`tests/races.rs`: each version recorded once, the history verifies, the agent keeps its change); offline and failure paths of the editor install; a large-project timing check (`tests/perf.rs`, run with `--ignored --release`). The LSP tests no longer fail on a busy machine: each stand-in program runs once before its timed part.
- **cli:** `tracewise mcp --agent <name>`, an MCP server for agents that live in an editor and have no hooks (Cursor, Windsurf, Cline, Roo, Continue, Copilot, Zed): `before_edit` and `after_edit` record the agent's changes as the agent's, exactly, with its reason, and `why`, `blame` and `log` answer in a few lines each. `tracewise agent mcp <editor> [--write]` prints or writes the project's MCP config and a short rules file. An agent that forgets `after_edit` is settled after 30 seconds of quiet, when it starts another task, and when the editor closes the server; files something else recorded meanwhile (and could not attribute) are claimed for the agent with its declared reason (`likely`). `record --json` now says who each change was recorded as, and the VS Code extension does not ask you why about an agent's save.
- **cli:** steps. `tracewise log` numbers every record of the history (`#9` at the end of each line, `step` in `--json`). `undo --steps N` goes back N steps, `undo --redo --steps N` forward, and `undo --to STEP` jumps so the project is as it was after that step; `--dry-run` lists what would happen. Each undo and redo is a step of its own, so back three and forward three adds six steps. Redo records now say which undo they put back.
- **cli:** `undo <change id> --and dependent|same-files|after` takes back a change together with later steps that may have built on it: those that changed the lines it wrote, every later step to its files, or every step after it. `--dry-run` lists what each would take back.
- **vscode, desktop app:** undoing a change offers those choices when they differ (`tracewise.undoScope` sets the VS Code answer in advance; the desktop app remembers the last choice).
- **vscode:** the Timeline shows step numbers (and "↩ undid #7"), with **Step back**, **Step forward** and a **Go to this step** button on each row, each asking first with the list of what would happen.
- **vscode:** fixes for the reason buttons after a save: a button's label (Bug fix, Refactor, New feature) was refused by the length check made for typed reasons, so no reason was stored while "reason saved" was shown; it now stores the label and shows the error if a note is refused. The buttons also appear when something else recorded the save first (another window, a read of the history that caught up on the disk), they show before the refresh instead of after it, and the history is not read while a save waits to be recorded. A **Tracewise: Say why this file changed** command asks again for the file's unexplained changes.
- **vscode:** the lines Tracewise has seen change are marked with a yellowish bar, and hovering one shows (the text at the end of the line is off by default; `tracewise.blame.inlineText` brings it back) who, when and why with links to show the change, add a reason or undo it. After a save, reason buttons (Same as last, Bug fix, Refactor, New feature, Type my own…) appear in the status bar and stay until you answer, click ×, or close the file (`tracewise.askWhySeconds` makes them go away by themselves); they never block the editor. A **Tracewise** view in the activity bar has the desktop app's Timeline, Needs a reason and Status.

### Fixed
- **worktrees:** each linked git worktree has its own history, locks and notices. All worktrees shared one, kept by relative path, so one edit in a worktree was recorded as several (every switch between two checkouts looked like an edit, often under the person's name), an agent was told of edits made in another checkout, and a lock in one checkout refused an edit in another. A worktree's history starts by itself; the project id and sharing stay the main checkout's. Records already mixed into the main history stay there.
- **shims:** an agent's shell edit is no longer refused by the lock its own hook had just taken when the process chain gives no session id.
- **cli:** `undo --actor` (and `--session`, `--intent`) puts back files the actor deleted; it skipped them.
- **cli:** `blame` refuses a path outside the project; a damaged history database says so instead of "schema 0".
- **app:** with no project to show, one plain message replaces the error banners.
- **daemon:** `daemon.log` is rotated while the daemon runs, not only when it starts. `daemon stop` says so when the daemon did not stop, instead of reporting success and letting a second one start.
- **capture:** a program that reuses the process id of a closed terminal is no longer mistaken for it.
- **blame:** a change that was queued because the database was busy now gets its lines.
- **shims:** `cp -t`, `mv -t`, `ln -t` and `--target-directory` name the right destination.
- **editors:** a Zed extension reinstall that fails keeps the old extension.
- **share:** `tracewise share init` works on a fresh project; before, every `share` command asked for `[profile] share = true` to be written by hand first.
- **share:** two machines set up within about a second got the same device id, and the second could not push. New ids are random. A push that fails while preparing its batch no longer leaves an unsigned one behind, which made `doctor --rebuild` fail.
- **cli:** `undo --steps` and `undo --to` no longer stop at a binary or oversize file; they leave it as it is, say so, and take back the other steps.
- **vscode:** the extension's CI build failed on pnpm's check of install scripts.
- **deps:** `serde_json` updated for three advisories.
- **docs:** the desktop app page's link to the one-line install.
- **history:** `git gc`, a rebase or an amend can no longer delete file versions the history needs: Tracewise now keeps its own copy of every version, also of ones already in the project's git objects. It takes about one compressed copy of the files more disk space. Versions recorded earlier that only git holds are copied over once, by the first history command or the daemon, as long as git still has them.
- **setup:** `setup` and `uninstall` no longer drop every line after Tracewise's block in a shell file when the block's end line is missing.
- **git:** the git wrapper found the command in `git -C dir checkout x` or `git -c k=v commit` by taking the first word without a dash, so the files such a command changed were recorded late and with no cause; it now uses the same command detection as the rest.
- **capture:** a burst of attribute events from the strict sensor (`xattr -r` over thousands of files) no longer starts one thread and one scan process per path; they are gathered and scanned once per repository.
- **mcp:** a call to the program that never finishes is stopped after 30 seconds instead of blocking every later call, and file names that look like options are passed as names.
- **cli:** a change a hook had written to the spool while the database was busy no longer sets a file back to an older version when a newer record of it exists.
- **doctor:** `doctor --verify` and the missing-version check read only the columns they need, not every full record.
- **locks:** an error while taking several locks at once no longer leaves a transaction open that failed every later lock call of a long-running process.
- **share:** a crash while saving the device key, the pinned keys or the encryption key ring left an empty file, and the next push or key command then made a new key in its place (old encrypted history unreadable, pushes refused). These files are written to a temporary file and renamed, and a file that cannot be read is an error, never replaced.
- **hooks:** the protection of Tracewise's own files (and the agents' hook settings) is checked after resolving symlinks and the real letter case, so `.Claude/Settings.json` or a link into the Tracewise folder no longer gets past it on a case-insensitive disk.
- **share:** `fetch` asks only about commits made since its last fetch of each device, not every commit of the whole history.
- **git:** a user alias (`git co` for `checkout`) is judged by the command it runs, a shell alias counts as changing files, and `git worktree remove`/`move`/`prune` are no longer read-only.
- **cli:** a scan no longer holds the content of every new file in memory until the end (1,200 new files of 180 KB used 284 MB, now 10 MB).
- **share:** `share push` sends a long backlog in batches of at most 20,000 records; one batch over what `fetch` accepts (100,000 records, 50 MB) was refused by every other machine, and the refusal blocked all later batches.
- **share:** importing batches from two devices whose times overlap no longer takes a file back to an older version or adds the older record's lines to the line map; the file stays as its newest record left it.
- **cli:** recording a save got slower as a file's history grew (each save read every line slot the file ever had: 778 steps/s at 100k steps, 289 at 300k); it now looks up only the highest one. `log` numbered its steps by reading the whole history on every call, however few rows it showed; it now reads only the records from the oldest one shown. Deleting many records no longer checks each reason against the whole history (990,000 records: 364 s; now about 4 s per 200,000). `why` read every record of the file to list the few before the line's change (489 ms at 10,000 records per file); it now reads only those, and `why --json` lists the 20 newest instead of all. A merge kept a row per merged record next to the history (683 MB to 764 MB for 1M records); it is now one byte on the record itself, and marks an earlier build kept as rows move into it on open. `ignore --prune --older-than` on an ignored file that still had newer records made the lines of the removed ones read as written before Tracewise started; they now say forgotten. `forget --older-than` deleted the record where the history starts (the baseline); it now stays, as with `--keep-last`. `restore` wrote the file in place, so a crash mid-write left half of it; it now writes beside it and renames, like `undo`, and both keep the file's permissions. `ignore --prune` reported only the database's size; it now counts the stored versions too, as `forget` does. Choosing what `forget` and `ignore --prune` delete no longer reads every record in full (only ids, paths, times and who).
- **cli:** a duration with an unknown unit (`--older-than 1s`) is refused; it used to be read as days.
- **cli:** versions packed by `doctor --gc` could not be read back in a project without git, or when the project's data lives in Tracewise's home folder (its name has a `:`, which git took as a list separator): undo, restore, show and `doctor --verify` then said the version was missing.

## [0.0.1-beta] - 2026-11-23

First public beta of the restarted repository: everything below, plus the desktop app with its menu bar and the Zed and VS Code extensions.

### Changed
- **cli:** a reason can be as short as you like (`fix`, `wip`); only an empty one is refused. Before, anything under 12 characters or a bare word such as `fix` was rejected with "reason too short or generic".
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
