import { actorLabel, groupRuns, isChangeId, relativeTime, type Actor, type BlameRow } from "./format.ts";

// What marks a changed line and what its hover says, as plain functions (no VS Code API), so they are tested without an editor.

export type MarkKind = "agent" | "human" | "other";

export function markKind(actor: Actor): MarkKind {
  return actor.kind === "agent" ? "agent" : actor.kind === "human" ? "human" : "other";
}

/** A stretch of lines one change wrote, 0-based and inclusive, with the kind of author that decides its colour. */
export interface Mark {
  kind: MarkKind;
  start: number;
  end: number;
}

/** Marks for the lines Tracewise has seen change. Lines from before Tracewise started are not marked: they are most of a file. */
export function marksFor(rows: BlameRow[]): Mark[] {
  return groupRuns(rows)
    .filter((run) => run.row.change !== "baseline")
    .map((run) => ({ kind: markKind(run.row.actor), start: run.start - 1, end: run.end - 1 }));
}

/** The commands a hover link may run. The hover is trusted for these only. */
export const HOVER_COMMANDS = ["tracewise.showChangeById", "tracewise.addReasonTo", "tracewise.undoById"] as const;

export function commandLink(command: (typeof HOVER_COMMANDS)[number], id: string): string {
  return `command:${command}?${encodeURIComponent(JSON.stringify([id]))}`;
}

/** The hover over a changed line: who, when, why, and what you can do about it. Links only for a real change id. */
export function hoverCard(row: BlameRow, lines: number, now: Date): string {
  const when = relativeTime(row.time, now);
  const head = `**${actorLabel(row.actor)}**${when ? ` · ${when}` : ""} · ${lines} line${lines === 1 ? "" : "s"}`;
  const why = row.why ? `\n\n${row.why}` : "\n\n_no reason given_";
  const links = isChangeId(row.change)
    ? `\n\n[Show change](${commandLink("tracewise.showChangeById", row.change)}) · [${row.why ? "Change the reason" : "Add a reason"}](${commandLink("tracewise.addReasonTo", row.change)}) · [Undo](${commandLink("tracewise.undoById", row.change)})`
    : "";
  return `${head}${why}${links}\n\nchange \`${row.change}\``;
}
