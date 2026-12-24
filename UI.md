# Desktop app (preview)

The desktop app shows what Tracewise records: a live timeline of changes, who is working now, file history line by line, undo, and the health of the installation. It holds no data of its own. Every read and every action runs the `tracewise` program, so the app and the command line always agree.

## Install

1. Download the `.dmg` for your Mac from the [latest release](https://github.com/cmdworks/tracewise/releases/latest): `tracewise-desktop-<version>-macos-arm64.dmg` (Apple silicon) or `-x86_64.dmg` (Intel). A `.sha256` file sits next to each.
2. Open it and drag Tracewise to Applications.
3. The app is not signed by Apple yet, so macOS blocks the first start. Either right-click the app and choose **Open**, or clear the download flag once:

```bash
xattr -dr com.apple.quarantine /Applications/Tracewise.app
```

### The command line

The app needs the `tracewise` program. At start it looks in `~/.tracewise/bin`, then in `PATH`. When it finds none it shows a screen with:

- **Install the command line** — installs the copy inside the app (no download; a development build fetches the release installer of its own version) (the same as the [one-line install](README.md#install)): programs, command wrappers, shell hook and watcher in `~/.tracewise`. No password is asked.
- **Check again** — after you installed it yourself.
- The one-line command, to copy into a terminal instead.

If the installer fails, its last lines are shown on that screen.

## Using it

Pick a project (one that `tracewise init` has registered) in the sidebar; the app remembers the project, the tab and the open file.

| Tab | Key | What it shows |
|---|---|---|
| Timeline | `1` | Every change, newest first, with a diff inspector; search and filter by actor |
| Now | `2` | Who is working: agents, pending changes with no reason, locks, background commands |
| Files | `3` | One file line by line: who wrote each line and why |
| Undo | `4` | Steps (back, forward, go to a step number), batch rollback by actor, and the undoes so far, with redo |
| Projects | `5` | The projects Tracewise watches and the daemon |
| Health | `6` | The installation check (`tracewise doctor`) |
| Settings | `7` | Configuration and sharing |

Other keys: `j`/`k` or the arrow keys move through changes, `/` searches, `u` undoes the selected change (after a preview), `b` opens its file, `i` toggles the inspector, `r` refreshes, `⌘B` hides the sidebar, `?` lists the keys.

Undo works on lines, not whole files, and every undo is itself recorded. See [Getting started](docs/getting-started.md#6-go-back).

**Undo one change with later steps.** The undo dialog lists the ways to undo it that differ: only that step, it and the later steps that changed its lines, it and the later steps to the same files, or it and everything after. When nothing later is affected there is nothing to ask. The last choice is remembered.

**Steps.** The top card of the Undo tab goes back and forward through the history a step at a time. Every record is a step (`tracewise log` shows it as `#9`), and an undo or a redo is a step too, so back three and forward three adds six. **Step back**, **Step forward** and **Go to step N** first list what would be undone or put back; **Confirm** runs it, one `undo` per step, and stops at the first conflict with what was done recorded. See [how it works](docs/how-it-works.md#steps-going-back-and-forward-a-step-at-a-time).

## The menu bar

The app also lives in the macOS menu bar. Its icon says whether Tracewise is recording: a filled disc when the watcher or agent hooks are recording, a ring when nothing records live, and a ring with an exclamation mark when something needs a look (the watcher is installed but not running, settings disagree, or `tracewise` is missing). The menu reads from top to bottom:

1. **The state**, with a green, grey or yellow dot: *Recording*, *Nothing records live* or *Needs attention*, then the capture preset and the agents whose hooks are installed, and anything that disagrees.
2. **The project** (a submenu of your projects; the first one that is not in the system's temporary folder is chosen at first; choosing one also switches the open window to it), the **last change** (who made it, such as `you via Zed` or `claude`, when, and its reason), and how many changes have **no reason** yet, which opens the app.
3. **The watcher**: running or not, with *Stop watcher* or *Start watcher*.
4. **What you can do about it**, each asking first and saying how it went:
   - *Add a reason to the latest change…* (a small text box);
   - *Undo the agent's last half hour…* (shows what would be undone; your own edits stay);
   - *Background jobs* and *Locks*, with *Stop* and *Release* for each;
   - *Share* → send or get history, when sharing is on;
   - *Verify history*.
5. **Where to go**: *Open Tracewise…* (`⌘O`), *Open project in Terminal* (`⌘T`), *Change how much it watches…* (opens Terminal in the project: `tracewise capture use` is never run from a click, because it changes your shell startup files), *Preferences*, and *Quit Tracewise* (`⌘Q`).

**Preferences:** *Start at login* writes (or removes) a launch agent that starts the app with only its icon at your next login. *Notifications* are off until you turn them on; then you hear when the watcher stops on its own, when a new problem appears, and (once an hour at most) when five or more changes have no reason yet. Nothing else.

Nothing polls on a short timer: the app asks the system to report writes to the history files, and the menu and the open window read again about a quarter of a second after one (a burst of writes counts as one). A slow check every 30 to 60 seconds remains in case a report is missed. Closing the window leaves the app in the menu bar; *Quit* ends it. Start it with `--menubar` to show only the icon, with no window and no Dock icon. It reads the same allow-listed `tracewise` commands as the rest of the app and acts as you; `capture use` and `doctor --rebuild` are still refused.

## What the app may do

The app is a thin window on the command line, with limits that cannot be turned off from the page:

- It runs only a fixed list of subcommands (`status`, `log`, `show`, `undo`, `doctor` and so on). `setup`, `uninstall`, `init` and shell commands are not on it.
- It acts only on repositories Tracewise already knows, and refuses paths with `..` or links that lead elsewhere.
- Output and run time are bounded; a command over either is stopped.
- It runs as you: variables that mark an agent session are removed, so its actions are attributed to you.

The one exception is the install screen above, which runs the release installer only when you press the button.

## Build and develop

From `ui/` (needs Node 22, pnpm and a stable Rust):

```bash
pnpm install
pnpm tauri dev                  # the native app with hot reload
pnpm check && pnpm test         # type-check and unit tests
pnpm tauri build --bundles dmg  # a disk image in ui/src-tauri/target/release/bundle/dmg
```

The Rust side has its own tests, which need a built command line:

```bash
cargo build --release --workspace
TRACEWISE_BIN=$PWD/target/release/tracewise cargo test --manifest-path ui/src-tauri/Cargo.toml
```

To work on the page in an ordinary browser against real history, see [ui/README.md](ui/README.md).

## Releases

Pushing a version tag builds the command-line archives and one disk image per Mac type, and attaches them, with checksums, to the same release. The versions of the app and the command line move together (`scripts/release.sh`).

Signing and notarizing the disk image needs an Apple Developer ID and is not set up yet; until then the app is a preview and the first-start step above applies.
