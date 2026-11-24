import type { ChangeItem } from "./types";

export interface UndoEntry {
  /** The undo record itself (its id is what `tracewise undo --redo` takes). */
  undo: ChangeItem;
  /** The change it put back, when Tracewise named it. */
  undid: string | null;
  /**
   * A redo recorded now names the undo it put back, so that is exact. An older redo record does not, so for those this is a
   * judgement: a later redo of the same file exists. It is shown as "likely redone", and the Redo button is withheld only then.
   */
  likelyRedone: boolean;
}

/** The newest undos among the given changes (newest first), each with whether a later redo of the same file exists. */
export function recentUndos(changes: ChangeItem[], limit = 20): UndoEntry[] {
  return changes
    .filter((c) => c.op === "undo")
    .slice(0, limit)
    .map((undo) => ({
      undo,
      undid: undo.undoes?.[0] ?? null,
      likelyRedone: changes.some(
        (r) =>
          r.op === "redo" &&
          (r.undoes?.length ? r.undoes.includes(undo.id) : r.path === undo.path && (r.time?.start ?? "") > (undo.time?.start ?? ""))
      )
    }));
}
