import * as path from "node:path";
import * as vscode from "vscode";
import { WhyPrompt, type Choice, type PromptUi } from "./ask.ts";
import { ChangesProvider, StatusProvider } from "./views.ts";
import { HOVER_COMMANDS, hoverCard, marksFor } from "./marks.ts";
import { askableChanges, pendingIdsFor, pendingRows, planLines, scopeChoices, SCOPES, statusRows, timelineRows, type LogChange, type PendingChange, type Row, type Scope } from "./timeline.ts";
import { changeAtLine, labelsFor, tooBig } from "./blame.ts";
import { check, run, type Result } from "./cli.ts";
import { actorLabel, groupRuns, isChangeId, type BlameRow } from "./format.ts";
import { debouncedPerKey, pathToRecord } from "./save.ts";
import { viewOf, type State } from "./status.ts";
import { Pages, pagePath, SCHEME } from "./readonly.ts";

const READ_TIMEOUT_MS = 3000;
const RECORD_TIMEOUT_MS = 10_000;

/** What blame said about each open, saved file: so a command can find the change under the cursor without asking again. */
const blameOf = new Map<string, BlameRow[]>();
/** Bumped for every blame of a file: an answer that arrives after a newer one started is dropped. */
const generation = new Map<string, number>();

export function activate(context: vscode.ExtensionContext): void {
  const output = vscode.window.createOutputChannel("Tracewise");
  const bar = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 0);
  const decoration = vscode.window.createTextEditorDecorationType({
    after: { margin: "0 0 0 2.5em", color: new vscode.ThemeColor("editorCodeLens.foreground"), fontStyle: "italic" },
  });
  // a yellowish bar and a light wash on the lines Tracewise has seen change: who, when and why show on hover, not in the text
  const markDecoration = vscode.window.createTextEditorDecorationType({
    isWholeLine: true,
    borderStyle: "solid",
    borderWidth: "0 0 0 3px",
    borderColor: new vscode.ThemeColor("charts.yellow"),
    overviewRulerColor: new vscode.ThemeColor("charts.yellow"),
    overviewRulerLane: vscode.OverviewRulerLane.Left,
    backgroundColor: "rgba(240, 178, 92, 0.07)",
  });
  context.subscriptions.push(output, bar, decoration, markDecoration);

  // diffs and line histories open as read-only pages: closing one never asks to save it
  const pages = new Pages();
  context.subscriptions.push(vscode.workspace.registerTextDocumentContentProvider(SCHEME, { provideTextDocumentContent: (uri) => pages.get(uri.path) }));
  async function showPage(title: string, kind: "diff" | "json", text: string, focus: boolean): Promise<void> {
    const at = pagePath(title, kind);
    pages.put(at, text);
    const doc = await vscode.workspace.openTextDocument(vscode.Uri.from({ scheme: SCHEME, path: at }));
    await vscode.window.showTextDocument(doc, { preview: true, viewColumn: vscode.ViewColumn.Beside, preserveFocus: !focus });
  }

  // The quick "why?" after a save: a few status bar buttons that go away by themselves. Nothing is modal and nothing waits for it.
  const askItems = Array.from({ length: 7 }, (_, i) => vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 1000 - i));
  let shownChoices: Choice[] = [];
  let onPick: ((choice: Choice) => void) | undefined;
  const short = (text: string) => (text.length > 30 ? `${text.slice(0, 29)}…` : text);
  const promptUi: PromptUi = {
    show(title, choices, pick) {
      shownChoices = choices;
      onPick = pick;
      askItems[0].text = `$(comment) Why did ${title} change?`;
      askItems[0].tooltip = "Pick a reason, or dismiss this. It also goes away when you close the file.";
      askItems[0].backgroundColor = new vscode.ThemeColor("statusBarItem.warningBackground");
      askItems[0].show();
      askItems.slice(1, 6).forEach((item, i) => {
        const choice = choices[i];
        if (!choice) return item.hide();
        item.text = short(choice.label);
        item.tooltip = choice.custom ? "Type your own reason" : `Use "${choice.reason}" as the reason`;
        item.command = { command: "tracewise.pickReason", title: choice.label, arguments: [i] };
        item.show();
      });
      askItems[6].text = "$(close)";
      askItems[6].tooltip = "Dismiss: no reason for these changes";
      askItems[6].command = "tracewise.dismissReason";
      askItems[6].show();
    },
    hide() {
      askItems.forEach((item) => item.hide());
    },
  };
  const prompt = new WhyPrompt(promptUi, () => vscode.workspace.getConfiguration("tracewise").get<number>("askWhySeconds", 0));
  context.subscriptions.push(...askItems, { dispose: () => prompt.dismiss() });

  const settings = () => vscode.workspace.getConfiguration("tracewise");
  const program = () => settings().get<string>("path")?.trim() || "tracewise";
  const folderOf = (file: string) => path.dirname(file);

  /** Whether the extension may run Tracewise now: not in a folder the person has not trusted. */
  async function use(needs: string[]): Promise<"ok" | "missing" | "old" | "newer" | "untrusted"> {
    if (!vscode.workspace.isTrusted) return "untrusted";
    return check(program(), needs);
  }

  function show(state: State): void {
    const view = viewOf(state);
    bar.text = view.text;
    bar.tooltip = view.tooltip;
    bar.command = view.command;
    bar.show();
  }

  function stateOfFailure(r: Extract<Result, { ok: false }>): State {
    if (r.reason === "not-a-project") return { kind: "not-tracked" };
    if (r.reason === "missing") return { kind: "missing" };
    return { kind: "error", message: r.message };
  }

  async function refreshStatus(editor: vscode.TextEditor | undefined): Promise<void> {
    const file = editor?.document.uri.scheme === "file" ? editor.document.uri.fsPath : undefined;
    if (!file) return;
    const usable = await use(["json-contract"]);
    if (usable !== "ok") return show({ kind: usable });
    const opts = { program: program(), cwd: folderOf(file), timeoutMs: READ_TIMEOUT_MS };
    const status = await run(["status"], opts);
    if (!status.ok) return show(stateOfFailure(status));
    const pending = await run(["pending"], opts);
    const mode = (status.json as { capture?: { mode?: string } }).capture?.mode ?? "full";
    show({ kind: "tracked", mode, pending: pending.ok && Array.isArray(pending.json) ? pending.json.length : 0 });
  }

  function clearLabels(file: string): void {
    blameOf.delete(file);
    generation.set(file, (generation.get(file) ?? 0) + 1);
    for (const editor of vscode.window.visibleTextEditors) {
      if (editor.document.uri.fsPath !== file) continue;
      editor.setDecorations(decoration, []);
      editor.setDecorations(markDecoration, []);
    }
  }

  async function refreshBlame(editor: vscode.TextEditor | undefined): Promise<void> {
    if (!editor || editor.document.uri.scheme !== "file") return;
    const document = editor.document;
    const file = document.uri.fsPath;
    clearLabels(file);
    // the labels describe the file on disk: with unsaved edits the lines would be off, so there are none until it is saved
    if (!settings().get<boolean>("blame.enabled", true) || document.isDirty || tooBig(document.lineCount)) return;
    if ((await use(["json-contract"])) !== "ok") return;
    const mine = generation.get(file) ?? 0;
    const version = document.version;
    const result = await run(["blame", file], { program: program(), cwd: folderOf(file), timeoutMs: READ_TIMEOUT_MS });
    // typing, or a newer refresh, started while the answer was on its way: it describes a file that is not on screen any more
    if (!result.ok || !Array.isArray(result.json) || generation.get(file) !== mine || document.version !== version || document.isDirty) return;
    const rows = result.json as BlameRow[];
    blameOf.set(file, rows);
    const now = new Date();
    const options: vscode.DecorationOptions[] = labelsFor(rows, now)
      .filter((label) => label.line < document.lineCount)
      .map((label) => {
        const range = document.lineAt(label.line).range;
        return {
          range: new vscode.Range(range.end, range.end),
          renderOptions: { after: { contentText: label.text } },
        };
      });
    // the text at the end of the line is opt-in; the hover over the marked line says the same, and more
    editor.setDecorations(decoration, settings().get<boolean>("blame.inlineText", false) ? options : []);
    const ranges: vscode.Range[] = [];
    for (const mark of marksFor(rows)) {
      if (mark.start >= document.lineCount) continue;
      ranges.push(new vscode.Range(mark.start, 0, Math.min(mark.end, document.lineCount - 1), 0));
    }
    editor.setDecorations(markDecoration, ranges);
  }

  async function refresh(editor = vscode.window.activeTextEditor): Promise<void> {
    if (saving.size > 0) return; // a save is waiting to be recorded: reading the history now would record it as nobody's
    await Promise.all([refreshBlame(editor), refreshStatus(editor), refreshViews()]);
  }

  /** Files saved whose `record` has not run yet. While there are any, nothing else reads the history: a read records what it finds on disk as nobody's, and would take the save away from `record`. */
  const saving = new Set<string>();

  /** The relative path Tracewise lists for `file` (its project root is what `status` says). */
  async function relativeToProject(file: string): Promise<string | undefined> {
    const status = await run(["status"], readOpts(folderOf(file)));
    const root = status.ok ? (status.json as { repo?: string }).repo : undefined;
    return root ? path.relative(root, file) : undefined;
  }

  /** Shows the reason buttons for these changes of `file`; a click stores the reason on each. Nothing waits for it. */
  function askWhyFor(file: string, changes: string[]): void {
    output.appendLine(`ask why: ${path.basename(file)}, ${changes.length} change${changes.length === 1 ? "" : "s"}`);
    prompt.ask(
      file,
      path.basename(file),
      async (why, typed) => {
        let failed: string | undefined;
        for (const id of changes) {
          // a button's label ("Bug fix") is short on purpose: --label skips the length check made for words a person types
          const n = await run(typed ? ["note", id, why] : ["note", id, why, "--label"], { program: program(), cwd: folderOf(file), timeoutMs: RECORD_TIMEOUT_MS });
          if (!n.ok) {
            output.appendLine(`note ${id}: ${n.message}`);
            failed = n.message;
          }
        }
        if (failed) vscode.window.showWarningMessage(`Tracewise: the reason was not saved: ${failed}`);
        else vscode.window.setStatusBarMessage("$(check) Tracewise: reason saved", 2000);
        await refresh();
      },
      async () => vscode.window.showInputBox({ prompt: `Tracewise: why did you change ${path.basename(file)}?`, placeHolder: "a short reason (Esc to skip)" }),
    );
  }

  const record = debouncedPerKey(150, (file) => {
    const savedAt = Date.now() - 1000;
    void (async () => {
      try {
        if ((await use(["record"])) !== "ok") return;
        const r = await run(["record", "--source", "vscode", file], { program: program(), cwd: folderOf(file), timeoutMs: RECORD_TIMEOUT_MS });
        if (!r.ok && r.reason !== "not-a-project") output.appendLine(`record ${file}: ${r.message}`);
        saving.delete(file);
        let changes: string[] = [];
        if (r.ok && settings().get<boolean>("askWhySave", true)) {
          const ids = ((r.json as { changes?: unknown })?.changes ?? []) as unknown[];
          changes = askableChanges(
            ids.filter((i): i is string => typeof i === "string"),
            (r.json as { stats?: { id: string; actor?: { kind?: string } }[] }).stats,
          );
          if (!ids.length) {
            // something else recorded the save first (another window, a read that caught up on the disk): ask about those changes
            const rel = await relativeToProject(file);
            const pending = rel ? await run(["pending"], readOpts(folderOf(file))) : undefined;
            if (rel && pending?.ok && Array.isArray(pending.json)) changes = pendingIdsFor(pending.json as PendingChange[], rel, savedAt);
            output.appendLine(`record ${path.basename(file)}: nothing new; ${changes.length} pending found`);
          }
        }
        // ask first, refresh after: the refresh runs several commands and the buttons should not wait for them
        if (changes.length) askWhyFor(file, changes);
        await refresh();
      } catch (e) {
        output.appendLine(`record ${file}: ${e instanceof Error ? e.message : String(e)}`);
        saving.delete(file);
      }
    })();
  });

  /** A file reloaded from disk (an agent or git changed it): the labels are stale, refresh once the changes stop. */
  const reloaded = debouncedPerKey(300, (file) => {
    const editor = vscode.window.visibleTextEditors.find((e) => e.document.uri.fsPath === file);
    if (editor && !editor.document.isDirty) void refresh(editor);
  });

  const lineChange = (): { file: string; line: number; row: BlameRow } | undefined => {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.uri.scheme !== "file" || editor.document.isDirty) return undefined;
    const file = editor.document.uri.fsPath;
    const row = changeAtLine(blameOf.get(file) ?? [], editor.selection.active.line);
    return row ? { file, line: editor.selection.active.line + 1, row } : undefined;
  };

  // ---- the sidebar: the desktop app's views (timeline, changes that need a reason, status) inside the editor ----
  let projectRoot: string | undefined;
  /** The project folder to ask about: the active file's folder (Tracewise finds the project from there), else the workspace. */
  const projectDir = (): string | undefined => {
    const editor = vscode.window.activeTextEditor;
    const file = editor?.document.uri.scheme === "file" ? editor.document.uri.fsPath : undefined;
    return (file && folderOf(file)) || vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  };
  const readOpts = (cwd: string, timeoutMs = READ_TIMEOUT_MS) => ({ program: program(), cwd, timeoutMs });
  const notUsable = (why: "missing" | "old" | "newer" | "untrusted"): string =>
    ({
      untrusted: "Trust this folder to see its history: Tracewise runs a program on your machine.",
      missing: "The tracewise program was not found. Install it, or set tracewise.path.",
      old: "This tracewise is too old for the extension. Update it.",
      newer: "This tracewise is newer than the extension understands. Update the extension.",
    })[why];

  async function loadList<T>(args: string[], rows: (json: unknown) => T[], empty: string): Promise<{ rows: T[]; message?: string }> {
    const cwd = projectDir();
    if (!cwd) return { rows: [], message: "Open a folder to see its history." };
    const usable = await use(["json-contract"]);
    if (usable !== "ok") return { rows: [], message: notUsable(usable) };
    const r = await run(args, readOpts(cwd));
    if (!r.ok) return { rows: [], message: r.reason === "not-a-project" ? "This folder is not a Tracewise project. Run `tracewise init` in it." : r.message };
    const list = rows(r.json);
    return { rows: list, message: list.length ? undefined : empty };
  }

  const timelineView = new ChangesProvider("change", () =>
    loadList(["log", "-l", "100"], (json) => (Array.isArray(json) ? timelineRows(json as LogChange[], new Date()) : []), "No changes recorded yet."),
  );
  const pendingView = new ChangesProvider("pending", () =>
    loadList(["pending"], (json) => (Array.isArray(json) ? pendingRows(json as PendingChange[]) : []), "Every change has a reason."),
  );
  const statusView = new StatusProvider(async () => {
    const cwd = projectDir();
    if (!cwd) return { rows: [], message: "Open a folder to see its status." };
    const usable = await use(["json-contract"]);
    if (usable !== "ok") return { rows: [], message: notUsable(usable) };
    const r = await run(["status"], readOpts(cwd));
    if (!r.ok) return { rows: [], message: r.reason === "not-a-project" ? "This folder is not a Tracewise project." : r.message };
    const status = r.json as Parameters<typeof statusRows>[0];
    projectRoot = status.repo;
    return { rows: statusRows(status) };
  });
  timelineView.view = vscode.window.createTreeView("tracewise.timeline", { treeDataProvider: timelineView });
  pendingView.view = vscode.window.createTreeView("tracewise.pending", { treeDataProvider: pendingView });
  statusView.view = vscode.window.createTreeView("tracewise.status", { treeDataProvider: statusView });
  context.subscriptions.push(timelineView.view, pendingView.view, statusView.view);

  async function refreshViews(): Promise<void> {
    await Promise.all([timelineView.refresh(), pendingView.refresh(), statusView.refresh()]);
  }

  /** A command from a hover link gets the change id; one from a sidebar row gets the row. */
  const idOf = (arg: Row | string | undefined): string | undefined => (typeof arg === "string" ? arg : arg?.id);

  async function showChange(arg: Row | string | undefined): Promise<void> {
    const id = idOf(arg);
    const cwd = projectDir();
    if (!id || !isChangeId(id) || !cwd) return;
    const r = await run(["show", id], readOpts(cwd, RECORD_TIMEOUT_MS));
    if (!r.ok) return void vscode.window.showWarningMessage(`Tracewise: ${r.message}`);
    const c = r.json as { actor: BlameRow["actor"]; op: string; path: string; why: string | null; diff?: string };
    const head = [`# ${actorLabel(c.actor)} · ${c.op} ${c.path}`, c.why ? `# why: ${c.why}` : "# no reason given", `# change ${id}`, "", ""].join("\n");
    await showPage(`${path.basename(c.path)} · ${actorLabel(c.actor)} · ${id.slice(-6)}`, "diff", head + (c.diff ?? "(no diff recorded for this change)"), false);
  }

  async function addReason(arg: Row | string | undefined): Promise<void> {
    const id = idOf(arg);
    const cwd = projectDir();
    if (!id || !isChangeId(id) || !cwd) return;
    const why = await vscode.window.showInputBox({ prompt: "Why was this changed?", placeHolder: "a short reason (Esc to cancel)" });
    if (!why?.trim()) return;
    const n = await run(["note", id, why.trim()], readOpts(cwd, RECORD_TIMEOUT_MS));
    if (!n.ok) return void vscode.window.showWarningMessage(`Tracewise: ${n.message}`);
    vscode.window.setStatusBarMessage("$(check) Tracewise: reason saved", 2000);
    await refresh();
  }

  /**
   * Moves through the history a step at a time (`undo --steps N`, `--redo --steps N`, `--to STEP`). Shows what would happen first and
   * asks; every step taken is recorded as a step of its own, so this can itself be gone back through.
   */
  async function moveSteps(args: string[], title: string): Promise<void> {
    const cwd = projectDir();
    if (!cwd) return;
    // an older tracewise has no `undo --steps`: say so instead of showing its usage error
    if ((await use(["steps"])) !== "ok") return void vscode.window.showWarningMessage("Tracewise: stepping through the history needs a newer tracewise program. Update it.");
    const opts = readOpts(cwd, RECORD_TIMEOUT_MS * 6);
    const preview = await run([...args, "--dry-run"], opts);
    if (!preview.ok) return void vscode.window.showWarningMessage(`Tracewise: ${preview.message}`);
    const plan = preview.json as { plan: { action: string; step?: number | null; path?: string | null }[]; note?: string };
    if (!plan.plan.length) return void vscode.window.showInformationMessage(`Tracewise: ${plan.note ?? "nothing to do"}`);
    const lines = planLines(plan.plan);
    const answer = await vscode.window.showWarningMessage(
      `${title}: ${plan.plan.length} step${plan.plan.length === 1 ? "" : "s"}`,
      {
        modal: true,
        detail: `${lines.join("\n")}\n\nEach one is recorded as a step of its own, so this can be gone back through too. Files with unsaved changes in an editor are not protected: save or close them first.`,
      },
      "Go",
    );
    if (answer !== "Go") return;
    const r = await run(args, opts);
    if (!r.ok) vscode.window.showWarningMessage(`Tracewise: ${r.message}`);
    await refresh();
  }

  /** The single-change undo, for a tracewise program too old to take `--and`. */
  async function legacyUndo(id: string, cwd: string): Promise<void> {
    const opts = readOpts(cwd, RECORD_TIMEOUT_MS);
    // ask first whether it can be undone at all: a change that was hash-only or conflicts is refused here, with the reason
    const preview = await run(["undo", id, "--dry-run"], opts);
    if (!preview.ok) return void vscode.window.showWarningMessage(`Tracewise cannot undo this change: ${preview.message}`);
    const shown = await run(["show", id], opts);
    const c = shown.ok ? (shown.json as { actor: BlameRow["actor"]; path: string; why: string | null }) : undefined;
    const detail = c ? `${actorLabel(c.actor)} changed ${c.path}${c.why ? `: ${c.why}` : ""}` : `change ${id}`;
    const answer = await vscode.window.showWarningMessage(
      `Undo change ${id}?`,
      { modal: true, detail: `${detail}\n\nOnly the lines this change wrote are taken back; your later edits to other lines stay.` },
      "Undo",
    );
    if (answer !== "Undo") return;
    const r = await run(["undo", id], opts);
    if (!r.ok) vscode.window.showWarningMessage(`Tracewise: ${r.message}`);
    await refresh();
  }

  /**
   * Undoes one change. Later steps may have built on it, so how much to take back along with it is a choice: only it, the later
   * steps that changed its lines, the later steps to its files, or everything after it. `tracewise.undoScope` fixes the answer;
   * "ask" (the default) shows the choices that differ, and none at all when nothing later is affected.
   */
  async function undoChange(arg: Row | string | undefined): Promise<void> {
    const id = idOf(arg);
    const cwd = projectDir();
    if (!id || !isChangeId(id) || !cwd) return;
    if ((await use(["steps"])) !== "ok") return legacyUndo(id, cwd);
    const opts = readOpts(cwd, RECORD_TIMEOUT_MS * 2);
    const plans: Partial<Record<Scope, { action: string; step?: number | null; path?: string | null }[]>> = {};
    for (const scope of SCOPES) {
      const r = await run(["undo", id, "--and", scope, "--dry-run"], opts);
      if (!r.ok) return void vscode.window.showWarningMessage(`Tracewise cannot undo this change: ${r.message}`);
      plans[scope] = (r.json as { plan: { action: string; step?: number | null; path?: string | null }[] }).plan;
    }
    const choices = scopeChoices(plans);
    if (!choices.length) return void vscode.window.showInformationMessage("Tracewise: nothing to undo for this change.");
    const wanted = settings().get<string>("undoScope", "ask");
    let scope: Scope | undefined = choices.find((c) => c.scope === wanted)?.scope;
    // a fixed scope whose plan equals a smaller one's was left out (it would do the same): use the largest one that is still offered
    if (!scope && wanted !== "ask") {
      const limit = SCOPES.indexOf(wanted as Scope);
      scope = [...choices].reverse().find((c) => SCOPES.indexOf(c.scope) <= limit)?.scope ?? choices[0].scope;
    }
    if (!scope) {
      if (choices.length === 1) scope = choices[0].scope;
      else {
        const picked = await vscode.window.showQuickPick(
          choices.map((c) => ({ label: c.label, description: `${c.steps} step${c.steps === 1 ? "" : "s"}`, detail: c.detail, scope: c.scope })),
          { placeHolder: "Later steps may build on this change: how much should be taken back?", title: "Undo" },
        );
        scope = picked?.scope;
      }
    }
    if (!scope) return;
    await moveSteps(["undo", id, "--and", scope], "Undo");
  }

  context.subscriptions.push(
    vscode.commands.registerCommand("tracewise.refresh", () => refresh()),
    vscode.commands.registerCommand("tracewise.pickReason", (index: number) => {
      const choice = shownChoices[index];
      if (choice) onPick?.(choice);
    }),
    vscode.commands.registerCommand("tracewise.showChange", async () => {
      const at = lineChange();
      if (!at) return void vscode.window.showInformationMessage("Tracewise: no recorded change for this line (save the file first if you have edited it).");
      const r = await run(["why", `${at.file}:${at.line}`], { program: program(), cwd: folderOf(at.file), timeoutMs: READ_TIMEOUT_MS });
      if (!r.ok) return void vscode.window.showWarningMessage(`Tracewise: ${r.message}`);
      await showPage(`${path.basename(at.file)} line ${at.line} · why`, "json", JSON.stringify(r.json, null, 2), true);
    }),
    vscode.commands.registerCommand("tracewise.undoChange", async () => {
      const at = lineChange();
      if (!at || !isChangeId(at.row.change)) {
        return void vscode.window.showInformationMessage("Tracewise: no recorded change for this line (save the file first if you have edited it).");
      }
      await undoChange(at.row.change);
    }),
    vscode.commands.registerCommand("tracewise.stepBack", () => moveSteps(["undo", "--steps", "1"], "Step back")),
    vscode.commands.registerCommand("tracewise.stepForward", () => moveSteps(["undo", "--redo", "--steps", "1"], "Step forward")),
    vscode.commands.registerCommand("tracewise.view.goTo", (row: Row | undefined) =>
      row?.step ? moveSteps(["undo", "--to", String(row.step)], `Go back to step ${row.step}`) : undefined,
    ),
    vscode.commands.registerCommand("tracewise.showChangeById", showChange),
    vscode.commands.registerCommand("tracewise.addReasonTo", addReason),
    vscode.commands.registerCommand("tracewise.undoById", undoChange),
    vscode.commands.registerCommand("tracewise.view.refresh", () => refresh()),
    vscode.commands.registerCommand("tracewise.view.addReason", addReason),
    vscode.commands.registerCommand("tracewise.view.undo", undoChange),
    vscode.commands.registerCommand("tracewise.view.openFile", async (row: Row | undefined) => {
      if (row && projectRoot) await vscode.window.showTextDocument(vscode.Uri.file(path.join(projectRoot, row.path)));
    }),
    vscode.commands.registerCommand("tracewise.dismissReason", () => prompt.dismiss()),
    vscode.commands.registerCommand("tracewise.askWhyNow", async () => {
      const file = vscode.window.activeTextEditor?.document.uri.fsPath;
      if (!file) return;
      const rel = await relativeToProject(file);
      const pending = rel ? await run(["pending"], readOpts(folderOf(file))) : undefined;
      const ids = rel && pending?.ok && Array.isArray(pending.json) ? pendingIdsFor(pending.json as PendingChange[], rel) : [];
      if (!ids.length) return void vscode.window.showInformationMessage("Tracewise: every change to this file has a reason.");
      askWhyFor(file, ids);
    }),
    // the hover over a changed line: who, when, why, and what to do about it
    vscode.languages.registerHoverProvider(
      { scheme: "file" },
      {
        provideHover(document, position) {
          const rows = blameOf.get(document.uri.fsPath);
          if (!rows || document.isDirty) return undefined;
          const line = position.line + 1;
          const run = groupRuns(rows).find((r) => r.row.change !== "baseline" && line >= r.start && line <= r.end);
          if (!run) return undefined;
          const card = new vscode.MarkdownString(hoverCard(run.row, run.end - run.start + 1, new Date()));
          card.isTrusted = { enabledCommands: [...HOVER_COMMANDS] };
          return new vscode.Hover(card, document.lineAt(position.line).range);
        },
      },
    ),
    vscode.window.onDidChangeWindowState((state) => {
      if (state.focused) void refreshViews();
    }),
    vscode.commands.registerCommand("tracewise.showPending", async () => {
      const file = vscode.window.activeTextEditor?.document.uri.fsPath;
      if (!file) return;
      const opts = { program: program(), cwd: folderOf(file), timeoutMs: READ_TIMEOUT_MS };
      const [pending, status] = await Promise.all([run(["pending"], opts), run(["status"], opts)]);
      if (!pending.ok || !Array.isArray(pending.json)) return;
      // the paths are relative to the project, which is not always the folder VS Code opened
      const root = status.ok ? (status.json as { repo?: string }).repo : undefined;
      if (!root) return;
      const rows = pending.json as { id: string; path: string; actor: { kind: string; name?: string } }[];
      const picked = await vscode.window.showQuickPick(
        rows.map((p) => ({ label: p.path, description: actorLabel(p.actor), id: p.id })),
        { placeHolder: 'Changes without a reason (tracewise note <id> "why" adds one)' },
      );
      if (picked) await vscode.window.showTextDocument(vscode.Uri.file(path.join(root, picked.label)));
    }),
    vscode.window.onDidChangeActiveTextEditor((editor) => void refresh(editor)),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (e.document.uri.scheme !== "file" || e.contentChanges.length === 0) return;
      const file = e.document.uri.fsPath;
      // typing: the labels no longer match what is on screen. Not dirty after a change: the file was reloaded from disk.
      if (e.document.isDirty) clearLabels(file);
      else reloaded(file);
    }),
    vscode.workspace.onDidCloseTextDocument((doc) => {
      prompt.dismissFor(doc.uri.fsPath);
      blameOf.delete(doc.uri.fsPath);
      generation.delete(doc.uri.fsPath);
    }),
    vscode.workspace.onDidSaveTextDocument((doc) => {
      if (doc.uri.scheme !== "file") return;
      const folders = (vscode.workspace.workspaceFolders ?? []).map((f) => f.uri.fsPath);
      const file = pathToRecord(doc.uri.fsPath, folders, settings().get<boolean>("recordSaves", true));
      if (file) {
        saving.add(file);
        record(file);
      } else void refresh();
    }),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("tracewise")) void refresh();
    }),
    vscode.workspace.onDidGrantWorkspaceTrust(() => void refresh()),
  );

  void refresh();
}

export function deactivate(): void {}
