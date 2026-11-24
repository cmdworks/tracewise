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

export type UndoScope = "only" | "dependent" | "same-files" | "after";
export const UNDO_SCOPES: UndoScope[] = ["only", "dependent", "same-files", "after"];
export interface PlanStep {
  action: string;
  step: number | null;
  path: string | null;
}
export interface ScopeChoice {
  scope: UndoScope;
  label: string;
  steps: PlanStep[];
}

const SCOPE_LABEL: Record<UndoScope, string> = {
  only: "Only this step",
  dependent: "This step and the later steps that changed its lines",
  "same-files": "This step and the later steps to the same files",
  after: "This step and everything after it"
};

/**
 * The ways to undo one change, from the plan each scope gives. A scope that would take back exactly what a smaller one does is
 * left out, so when nothing later is affected there is one choice and nothing to ask.
 */
export function scopeChoices(plans: Partial<Record<UndoScope, PlanStep[]>>): ScopeChoice[] {
  const out: ScopeChoice[] = [];
  const seen: string[] = [];
  for (const scope of UNDO_SCOPES) {
    const plan = plans[scope];
    if (!plan?.length) continue;
    const key = plan.map((p) => p.step ?? p.path).join(",");
    if (seen.includes(key)) continue;
    seen.push(key);
    const more = plan.length - 1;
    out.push({ scope, label: SCOPE_LABEL[scope] + (more > 0 ? ` (${more} more)` : ""), steps: plan });
  }
  return out;
}

/** The choice to start on: the remembered scope, or the largest offered one that is not bigger than it. */
export function startingScope(choices: ScopeChoice[], remembered: string | null): UndoScope {
  const limit = UNDO_SCOPES.indexOf((remembered ?? "only") as UndoScope);
  const fit = [...choices].reverse().find((c) => UNDO_SCOPES.indexOf(c.scope) <= (limit < 0 ? 0 : limit));
  return (fit ?? choices[0])?.scope ?? "only";
}
