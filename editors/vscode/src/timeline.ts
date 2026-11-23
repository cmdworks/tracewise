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
}

/** One entry of `tracewise pending --json`. */
export interface PendingChange {
  id: string;
  path: string;
  actor: Actor;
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
}

export function rowFor(change: LogChange, now: Date): Row {
  const who = actorLabel(change.actor);
  const when = relativeTime(change.time.end, now);
  const hasReason = Boolean(change.why) && !change.why_auto;
  const description = [who, when, change.why].filter(Boolean).join(" · ");
  const tooltip = [`${change.op} ${change.path}`, `by ${who}${when ? `, ${when}` : ""}`, change.why ? `why: ${change.why}${change.why_auto ? " (automatic)" : ""}` : "no reason given", `change ${change.id}`].join("\n");
  return { id: change.id, label: change.path, description, tooltip, kind: markKind(change.actor), path: change.path, hasReason };
}

/** Newest first, as `log` answers them; the baseline (the project before Tracewise) is not a change. */
export function timelineRows(changes: LogChange[], now: Date, limit = 100): Row[] {
  return changes.filter((c) => c.op !== "baseline").slice(0, limit).map((c) => rowFor(c, now));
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
