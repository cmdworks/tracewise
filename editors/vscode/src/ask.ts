import { realTimers, type Timers } from "./save.ts";

/** One button of the quick prompt. `reason` is what is stored; `custom` opens a box to type one instead. */
export interface Choice {
  label: string;
  reason?: string;
  custom?: boolean;
}

/** What the prompt needs from the editor: show some buttons, take them away. Nothing here blocks. */
export interface PromptUi {
  show(title: string, choices: Choice[], pick: (choice: Choice) => void): void;
  hide(): void;
}

export const QUICK_REASONS = ["Bug fix", "Refactor", "New feature"];

/** The buttons: the last answer first (only once there is one), the usual reasons, and a way to type your own. */
export function choicesFor(last?: string): Choice[] {
  const out: Choice[] = [];
  if (last) out.push({ label: `Same as last: ${last}`, reason: last });
  for (const reason of QUICK_REASONS) out.push({ label: reason, reason });
  out.push({ label: "Type my own…", custom: true });
  return out;
}

/**
 * A short, non-blocking question after a save. The buttons stay for `seconds`, then go away by themselves: no answer means no
 * reason (Tracewise gives small changes an automatic one). A new save replaces the question that is showing. Nothing waits for it.
 */
export class WhyPrompt {
  private timer: unknown;
  private last: string | undefined;
  private readonly ui: PromptUi;
  private readonly seconds: () => number;
  private readonly timers: Timers;

  constructor(ui: PromptUi, seconds: () => number, timers: Timers = realTimers) {
    this.ui = ui;
    this.seconds = seconds;
    this.timers = timers;
  }

  /** Shows the buttons for `title`; `apply` stores a reason, `typeOwn` asks for one in a box the person opened on purpose. */
  ask(title: string, apply: (reason: string) => Promise<void> | void, typeOwn: () => Promise<string | undefined>): void {
    this.cancel();
    this.ui.show(title, choicesFor(this.last), (choice) => {
      this.cancel();
      this.ui.hide();
      void (async () => {
        const reason = choice.custom ? (await typeOwn())?.trim() : choice.reason;
        if (!reason) return;
        this.last = reason;
        await apply(reason);
      })();
    });
    this.timer = this.timers.set(() => {
      this.timer = undefined;
      this.ui.hide();
    }, Math.max(1, this.seconds()) * 1000);
  }

  /** Takes the buttons away now, for example when the window closes. */
  dismiss(): void {
    this.cancel();
    this.ui.hide();
  }

  private cancel(): void {
    if (this.timer !== undefined) this.timers.clear(this.timer);
    this.timer = undefined;
  }
}
