import { useState } from "react";
import { Check, Copy } from "@phosphor-icons/react";

// The one-line install, with a copy button; the same command is on the Install page and in the README.
export const INSTALL_CMD = "curl -fsSL https://raw.githubusercontent.com/cmdworks/tracewise/main/scripts/install.sh | sh";

export default function CopyCommand({ command = INSTALL_CMD, note }: { command?: string; note?: string }) {
  const [copied, setCopied] = useState(false);
  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // the command is on screen; copying is a convenience
    }
  }
  return (
    <div className="copycmd">
      <div className="copycmd-box">
        <span className="copycmd-p" aria-hidden="true">$</span>
        <code>{command}</code>
        <button type="button" onClick={copy} aria-label={copied ? "Copied" : "Copy the command"}>
          {copied ? <Check size={20} weight="duotone" /> : <Copy size={20} weight="duotone" />}
        </button>
        <span className="sr" role="status">{copied ? "Copied to the clipboard" : ""}</span>
      </div>
      {note ? <p className="copycmd-note">{note}</p> : null}
    </div>
  );
}
