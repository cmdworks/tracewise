# How it works

Tracewise keeps a second, much finer history next to git: one record for every change to every file, with its author, its reason and the exact lines it touched. This page explains how a change is noticed, who it is attributed to, how it is stored, and how undo works.

## The big picture

```mermaid
flowchart LR
    agents["Coding agents"] -- hooks --> core
    terminal["Your terminal"] -- shell hook --> core
    tools["Write tools<br/>sed · mv · cp · rm · tee"] -- command wrappers --> core
    git["git and git apps"] -- "git wrapper / hooks" --> core
    other["Any other write"] -- file watcher --> core

    you(["You"]) -- "log · blame · why · undo · restore" --> core

    core{{"tracewise-core"}} --> store

    subgraph store ["~/.tracewise/projects/&lt;id&gt;/"]
        db[("tracewise.db<br/>records, SQLite")]
        objects[("objects/<br/>file versions")]
    end

    store -. "push / fetch (optional)" .-> remote[("Git remote<br/>one ref per machine")]
```

One library, `tracewise-core`, owns the data. Several small programs are the ways in: each sees writes from a different place, and together they leave no gap.

## 1. Noticing a change

Changes are noticed by layers. Each layer knows something the others don't; the strongest evidence wins and improves the same record instead of creating a second one.

| Layer | What it sees | How sure it is of the author |
|---|---|---|
| **Agent hooks** | every edit and command of an agent that supports hooks (Claude Code, Codex, Cursor, Gemini, Antigravity) | exact: agent, session and reason |
| **Shell hook** | commands you type in zsh or bash | you |
| **Command wrappers** | `sed`, `mv`, `cp`, `rm`, `tee` run from any shell or script | from the process tree |
| **Git wrapper and git hooks** | checkouts, merges, pulls, resets — also from GitHub Desktop and editors | git |
| **File watcher** | every write on disk, from anything | unknown, or *you (likely)* when nothing else is active |
| **Strict sensor** *(optional)* | the exact process behind every write, from macOS's own security events | exact |

The watcher is optional (`capture.mode`, see [configuration](configuration.md#capture)). Without it (`agents` mode, or a watcher that is not running), a **catch-up scan** does its job at the moments that matter: before a command shows the history, and when an agent turn starts. It looks at each file's size and modification time and records what changed as `source = catch-up`, with the time it was found. At the start of an agent turn what it finds is attributed to the person, never to the agent whose turn it was.

Each layer opens a short **window**: "this actor may be changing these paths from now until then". When a file changes, Tracewise matches it against the open windows — agent first, then git, then your shell — and records the author with a confidence level: `exact`, `likely` or `unknown`. Commands run inside an agent's own shell belong to that agent, so Claude's `sed` and yours are told apart.

## 2. Recording a change

1. A layer names a path that may have changed.
2. Tracewise hashes the file (BLAKE3). If the hash is the one it already knows, nothing happened.
3. Otherwise it stores the new content once, computes the changed lines against the previous version, and updates the file's line map, so unchanged lines keep pointing at the change that wrote them.
4. It attributes the change (above), and links the command that caused it and the reason that covers it.
5. It writes the record.

A delete and a create with the same content become one **rename**. Large files (over 5 MB) and binary files are recorded by hash only. Symlinks and the executable bit are recorded too.

## 3. Reasons

A reason answers *why* a change was made, and is what `why` and `blame` show next to each line.

- **Agents** declare a reason before they edit: through their hooks, `tracewise note --why`, `tracewise run -m`, or `--note` on a wrapped command (`mv a b --note "why"`). Depending on the [reasons mode](configuration.md#reasons), Tracewise lets the edit through, warns, or denies it until a reason is given — and tells the agent exactly how to give one.
- **People** are never forced. Add a reason later with `tracewise note`, or just commit: the commit message becomes the reason of your changes that have none.
- At the start of each turn, an agent is told what *others* changed in the files it is working on, with their reasons — so it doesn't overwrite your fix without knowing.

## 4. Storage

Everything lives in `~/.tracewise/projects/<id>/`. A small marker file, `.tracewiseproject`, in the project root holds the project's id; the project does not need git:

| | |
|---|---|
| `tracewise.db` | the records, in SQLite (WAL mode) |
| `objects/` | the file versions, as git blobs. Tracewise keeps its own copy even of versions git has, because `git gc` deletes what no commit reaches; `tracewise doctor --gc` packs them with deltas and deletes the ones no record needs (after `forget`) |

The folder is outside your working tree, so git never sees it. Files are readable by you only. Measured sizes: 1,000 small edits take about 3 MB; 5,000 edits of 10–100 lines about 42 MB, with `log`, `blame` and `verify` each under 30 ms.

**Worktrees.** The worktrees of a repository are one project, but each linked worktree (`git worktree add`) has its own copy of every file, so it has its own history in `worktrees/<id>/` with the same files: its own changes, locks, blame and undo. It starts by itself the first time an agent or a command runs there, with the files as they are then. Sharing sends the main checkout's history. When a worktree's branch is merged, the main checkout records the merge as git's change; the worktree's own records, with their reasons, stay in its history. Removing a worktree leaves its history folder on disk.

By default each change is flushed to disk before it is reported as recorded, so even a power cut loses nothing.

## 5. Integrity

Every record carries the hash of the record before it — a hash chain. `tracewise doctor --verify` walks the chain and checks that every stored version is still there; any altered, removed or reordered record is detected. A small `chain-head` file next to the database also catches deletion of the newest records.

## 6. Undo, redo and restore

Undo works on **lines**. Taking back a change means removing exactly the lines it wrote, with a three-way merge against what the file looks like now:

- your later edits to other lines of the same file stay;
- if someone has since changed the very same lines, the conflict is listed and nothing is forced (`--strict` refuses any file edited since);
- `undo --actor`, `--session`, `--intent` and `--command` take back a whole set of changes at once — everything an agent did in an hour, one task, or one bulk command like a formatter run.

Every undo is recorded as a change of its own, and `redo` puts back exactly what an undo removed. `restore` replaces a whole file with its content at any change or time. History is never rewritten.

### Steps: going back and forward a step at a time

Every record of the history, whether a change, an undo or a redo, is a **step**, numbered from 1 in the order it was recorded (`tracewise log` shows `#9` at the end of each line, and `log --json` has a `step` field). Going back never deletes steps; it adds them:

```bash
tracewise undo --steps 3            # back three steps: one undo recorded per change taken back (3 more steps)
tracewise undo --redo --steps 2     # forward two: the newest undos are put back first (2 more steps)
tracewise undo --to 5               # the project as it was after step 5 (undoes later changes, or puts undone ones back)
tracewise undo --to 5 --dry-run     # always previewable: lists what would be undone or redone
```

So back three and forward three adds six steps, and the history says exactly what happened. Each step runs as the ordinary `undo` or `undo --redo` of one change: it keeps the same rules (an agent cannot undo a person's change, a conflict is refused with the reason) and the run stops at the first refusal, with what was done recorded and the count said ("2 of 3 steps done"). `--steps` and `--to` take no change id, actor or time window.

A binary file, or one too large to store, has no content to put back: `--steps` and `--to` leave it as it is, say so, and go on with the other steps.

### Undoing one step when later steps built on it

You have five steps and want to undo the third, but steps 4 and 5 may have built on it. Taking back only step 3 can then conflict. `--and` says how much to take back along with it:

```bash
tracewise undo <change id>                      # only this step (the default)
tracewise undo <change id> --and dependent      # it, and the later steps that changed the lines it wrote
tracewise undo <change id> --and same-files     # it, and every later step to the same files
tracewise undo <change id> --and after          # it, and every step after it
tracewise undo <change id> --and dependent --dry-run   # what each would take back
```

"Dependent" follows the lines step 3 wrote through the later changes to the file, as they move and as other steps edit them, so a later step in another part of the file stays. Each step taken back is recorded as an undo step of its own, newest first, so the whole thing can be stepped forward again (`undo --redo --steps N`). The editors and the desktop app show the choices that differ, and none when nothing later is affected. In VS Code, `tracewise.undoScope` sets the answer in advance; the desktop app remembers the last choice.

A jump is selective, like undo: it takes back the lines the later changes wrote and keeps what others did on other lines. It is not a snapshot of the whole project at that time. Where Tracewise did not see a change (for example an edit in a terminal under the `agents` capture preset), a jump cannot know about it; the line-by-line merge still protects what is on disk.

## 7. Locks

With the `coordination` [profile](configuration.md#profiles), Tracewise keeps two writers off one file:

- an agent that is about to edit a file takes a lock on it; another agent that tries the same file is **denied** before it writes, and told who holds it;
- after *you* save a file, agents wait a short grace period (20 s) before editing it;
- a person or script can't be stopped, but a write to a locked file is recorded as a conflict, and the holder is told at its next turn.

Locks are advisory, local to one machine, and hold within one checkout: the same file in another worktree is another copy. Locks expire after two minutes without activity; `tracewise lock list` and `tracewise lock release` manage them.

## 8. Speed and safety

The paths that run on every command — hooks, the shell hook, the wrappers — do at most a couple of indexed database queries: a hook answers in about 7 ms and a read-only git command through the wrapper adds under 3 ms. Heavy work (scanning, diffs, packing, sharing) runs in the background watcher. The one exception is the prompt hook when no watcher is running: it first does the catch-up scan (about 75 ms over 20,000 files, and it gives up waiting for the database after a quarter of a second).

Tracewise **fails open**: if anything in it goes wrong, git, your shell and your agents keep working. The only things it ever refuses are the ones you switch on: an agent edit without a reason (in `enforce` mode), an edit of a file another agent holds, and an agent trying to change Tracewise's own settings or history.

## 9. Privacy

Nothing leaves your machine unless you turn on [sharing](sharing.md). Before anything is stored, known secret shapes (AWS keys, GitHub tokens, bearer tokens, passwords in URLs) are masked in command text and reasons, and a file that contains a known credential is recorded by hash only, so the key is in no stored version. Ignored files (`.gitignore`, `.tracewiseignore`) are never recorded.
