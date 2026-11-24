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
 * A non-blocking question after a save. With `seconds` above zero the buttons go away by themselves after that long; at zero they
 * stay until they are answered, dismissed, or the file is closed. No answer means no reason (Tracewise gives small changes an
 * automatic one, and the change stays in the "needs a reason" list). A new save replaces the question that is showing. Nothing
 * waits for it.
 */
export class WhyPrompt {
  private timer: unknown;
  private last: string | undefined;
  private key: string | undefined;
  private readonly ui: PromptUi;
  private readonly seconds: () => number;
  private readonly timers: Timers;

  constructor(ui: PromptUi, seconds: () => number, timers: Timers = realTimers) {
    this.ui = ui;
    this.seconds = seconds;
    this.timers = timers;
  }

  /** Shows the buttons for `title` (`key` names the file); `apply` stores a reason (and whether the person typed it), `typeOwn` asks in a box the person opened on purpose. */
  ask(key: string, title: string, apply: (reason: string, typed: boolean) => Promise<void> | void, typeOwn: () => Promise<string | undefined>): void {
    this.cancel();
    this.key = key;
    this.ui.show(title, choicesFor(this.last), (choice) => {
      this.cancel();
      this.key = undefined;
      this.ui.hide();
      void (async () => {
        const reason = choice.custom ? (await typeOwn())?.trim() : choice.reason;
        if (!reason) return;
        this.last = reason;
        // `typed` is true for words the person wrote: those are checked for being too short or generic; a button's label is not
        await apply(reason, Boolean(choice.custom));
      })();
    });
    const seconds = this.seconds();
    if (seconds > 0) {
      this.timer = this.timers.set(() => {
        this.timer = undefined;
        this.key = undefined;
        this.ui.hide();
      }, Math.max(1, seconds) * 1000);
    }
  }

  /** The file was closed: its question goes away; another file's stays. */
  dismissFor(key: string): void {
    if (this.key === key) this.dismiss();
  }

  /** Takes the buttons away now, for example when the window closes. */
  dismiss(): void {
    this.cancel();
    this.key = undefined;
    this.ui.hide();
  }

  private cancel(): void {
    if (this.timer !== undefined) this.timers.clear(this.timer);
    this.timer = undefined;
  }
}
