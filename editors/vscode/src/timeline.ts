import { actorLabel, relativeTime, type Actor } from "./format.ts";
import { markKind, type MarkKind } from "./marks.ts";

// The rows of the sidebar, as plain data: what `tracewise log`, `pending` and `status` answer, turned into labels.

/** One entry of `tracewise log --json` (only what the sidebar uses). */
export interface LogChange {
  id: string;
  actor: Actor;
  op: string;
  path: string;
  time: { start: string; end: string };
  why: string | null;
  why_auto?: boolean;
  /** Its place in the whole history (`tracewise log` numbers every step). */
  step?: number;
  /** The changes this one reverses, when it is an undo or a redo. */
  undoes?: string[];
}

/** One entry of `tracewise pending --json`. */
export interface PendingChange {
  id: string;
  path: string;
  actor: Actor;
  time?: { start: string; end?: string };
}

export interface Row {
  id: string;
  label: string;
  description: string;
  tooltip: string;
  kind: MarkKind;
  /** Relative to the project root. */
  path: string;
  /** A reason a person or an agent gave, not an automatic one. */
  hasReason: boolean;
  /** The step number, when the history has one for it. */
  step?: number;
  /** An undo or a redo: a marker in the timeline, not a change you can undo or give a reason to. */
  marker: boolean;
}

export function rowFor(change: LogChange, now: Date, stepOf: Map<string, number> = new Map()): Row {
  const who = actorLabel(change.actor);
  const when = relativeTime(change.time.end, now);
  const hasReason = Boolean(change.why) && !change.why_auto;
  const marker = change.op === "undo" || change.op === "redo";
  // an undo or a redo says which steps it reversed: "↩ undid #7"
  const targets = (change.undoes ?? []).map((id) => stepOf.get(id)).filter((n): n is number => n !== undefined).map((n) => `#${n}`);
  const what = marker ? `${change.op === "undo" ? "↩ undid" : "↪ redid"}${targets.length ? ` ${targets.join(", ")}` : ""}` : "";
  const description = [change.step ? `#${change.step}` : "", who, what, when, marker ? "" : change.why].filter(Boolean).join(" · ");
  const tooltip = [
    `${change.step ? `step ${change.step}: ` : ""}${change.op} ${change.path}`,
    `by ${who}${when ? `, ${when}` : ""}`,
    marker ? what : change.why ? `why: ${change.why}${change.why_auto ? " (automatic)" : ""}` : "no reason given",
    `change ${change.id}`,
  ].join("\n");
  return { id: change.id, label: change.path, description, tooltip, kind: markKind(change.actor), path: change.path, hasReason, step: change.step, marker };
}

/** Newest first, as `log` answers them; the baseline (the project before Tracewise) is not a change. */
export function timelineRows(changes: LogChange[], now: Date, limit = 100): Row[] {
  const stepOf = new Map<string, number>();
  for (const c of changes) if (c.step !== undefined) stepOf.set(c.id, c.step);
  return changes.filter((c) => c.op !== "baseline").slice(0, limit).map((c) => rowFor(c, now, stepOf));
}

export function pendingRows(pending: PendingChange[]): Row[] {
  return pending.map((p) => ({
    id: p.id,
    label: p.path,
    description: `${actorLabel(p.actor)} · needs a reason`,
    tooltip: `${p.path}\nby ${actorLabel(p.actor)}\nno reason given\nchange ${p.id}`,
    kind: markKind(p.actor),
    path: p.path,
    hasReason: false,
    marker: false,
  }));
}

/** The facts the Status view lists, from `tracewise status --json`. */
export function statusRows(status: { repo?: string; changes?: number; daemon?: string; locks?: number; capture?: { mode?: string; preset?: string } }): { label: string; description: string }[] {
  const name = status.repo ? status.repo.split("/").filter(Boolean).pop() ?? status.repo : "this project";
  const capture = [status.capture?.preset, status.capture?.mode].filter(Boolean).join(" · ");
  return [
    { label: "Project", description: name },
    { label: "Capture", description: capture || "unknown" },
    { label: "Changes recorded", description: String(status.changes ?? 0) },
    { label: "Watcher", description: status.daemon ?? "unknown" },
    { label: "Locks", description: String(status.locks ?? 0) },
  ];
}

/** What `undo --steps`, `--redo --steps` or `--to` would do, as the lines of the confirmation. */
export function planLines(plan: { action: string; step?: number | null; path?: string | null }[], max = 8): string[] {
  const line = (a: (typeof plan)[number]) => `${a.action === "redo" ? "put back" : "take back"} ${a.step ? `#${a.step} ` : ""}${a.path ?? ""}`.trim();
  const shown = plan.slice(0, max).map(line);
  return plan.length > max ? [...shown, `… and ${plan.length - max} more`] : shown;
}

export type Scope = "only" | "dependent" | "same-files" | "after";
export const SCOPES: Scope[] = ["only", "dependent", "same-files", "after"];
type PlanStep = { action: string; step?: number | null; path?: string | null };

const SCOPE_LABEL: Record<Scope, string> = {
  only: "Only this step",
  dependent: "This step and the later steps that changed its lines",
  "same-files": "This step and the later steps to the same files",
  after: "This step and everything after it",
};

export interface ScopeChoice {
  scope: Scope;
  label: string;
  /** What it would take back, shortened. */
  detail: string;
  steps: number;
}

/**
 * The ways to undo one change, from the plan each scope gives. A scope that would take back exactly what a smaller one does is
 * left out, so when nothing later is affected there is one choice and no question to ask.
 */
export function scopeChoices(plans: Partial<Record<Scope, PlanStep[]>>): ScopeChoice[] {
  const out: ScopeChoice[] = [];
  const seen: string[] = [];
  for (const scope of SCOPES) {
    const plan = plans[scope];
    if (!plan?.length) continue;
    const key = plan.map((p) => p.step ?? p.path).join(",");
    if (seen.includes(key)) continue;
    seen.push(key);
    const more = plan.length - 1;
    out.push({
      scope,
      label: SCOPE_LABEL[scope] + (more > 0 ? ` (${more} more)` : ""),
      detail: planLines(plan, 4).join(", "),
      steps: plan.length,
    });
  }
  return out;
}

/**
 * The changes of one file that still have no reason and were recorded at or after `sinceMs`: what to ask about when something else
 * (another window, a read of the history that catches up on what changed on disk) recorded the save before `tracewise record` did.
 * `relPath` is relative to the project, as `pending` lists paths.
 */
export function pendingIdsFor(pending: PendingChange[], relPath: string, sinceMs = 0): string[] {
  const norm = (p: string) => p.replace(/\\/g, "/").replace(/^\.\//, "");
  return pending
    .filter((p) => p.actor?.kind !== "agent" && norm(p.path) === norm(relPath) && (!sinceMs || !p.time?.start || Date.parse(p.time.start) >= sinceMs))
    .map((p) => p.id);
}

/**
 * The changes a save made that are worth asking the person about: those recorded as a person's. A save recorded while an agent's
 * edit window was open is the agent's or unclear, and the agent gives its own reason, so no question is asked about it.
 * `stats` is what `tracewise record --json` lists (older programs list no actor: those are asked about, as before).
 */
export function askableChanges(ids: string[], stats: { id: string; actor?: { kind?: string } }[] | undefined): string[] {
  const kinds = new Map((stats ?? []).map((s) => [s.id, s.actor?.kind]));
  return ids.filter((id) => (kinds.get(id) ?? "human") === "human");
}
