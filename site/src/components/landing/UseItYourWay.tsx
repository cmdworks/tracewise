import * as Tabs from "@radix-ui/react-tabs";
import { AppWindow, Code, TerminalWindow } from "@phosphor-icons/react";

type Props = { base: string };

function Shot({ src, alt, w = 1920, h = 1080 }: { src: string; alt: string; w?: number; h?: number }) {
  return (
    <figure className="shot">
      <img src={src} width={w} height={h} loading="lazy" alt={alt} />
    </figure>
  );
}

function Sub({ items }: { items: { value: string; label: string; node: React.ReactNode }[] }) {
  return (
    <Tabs.Root defaultValue={items[0].value} className="tabs sub">
      <Tabs.List className="tablist" aria-label="Views">
        {items.map((i) => (
          <Tabs.Trigger key={i.value} value={i.value} className="tab">{i.label}</Tabs.Trigger>
        ))}
      </Tabs.List>
      {items.map((i) => (
        <Tabs.Content key={i.value} value={i.value} className="tabpanel">{i.node}</Tabs.Content>
      ))}
    </Tabs.Root>
  );
}

export default function UseItYourWay({ base }: Props) {
  const s = (p: string) => `${base}/screens/${p}`;
  const m = (p: string) => `${base}/media/${p}`;
  return (
    <Tabs.Root defaultValue="cli" className="tabs">
      <Tabs.List className="tablist" aria-label="How to use Tracewise">
        <Tabs.Trigger value="cli" className="tab"><TerminalWindow size={20} weight="duotone" aria-hidden /> CLI</Tabs.Trigger>
        <Tabs.Trigger value="app" className="tab"><AppWindow size={20} weight="duotone" aria-hidden /> Desktop app</Tabs.Trigger>
        <Tabs.Trigger value="editors" className="tab"><Code size={20} weight="duotone" aria-hidden /> Editors</Tabs.Trigger>
      </Tabs.List>

      <Tabs.Content value="cli" className="tabpanel">
        <div className="pane stack">
          <figure className="shot video">
            <video autoPlay loop muted playsInline poster={m("cli-poster.png")} aria-label="Terminal: tracewise log, blame, why and undo on a small project">
              <source src={m("cli.webm")} type="video/webm" />
              <source src={m("cli.mp4")} type="video/mp4" />
            </video>
          </figure>
          <div className="side">
            <ul className="points">
              <li><b>Every command speaks JSON</b> with <code>--json</code>, for scripts and agents.</li>
              <li><b>Hooks for your agents</b>: Claude Code, Codex, Cursor, Gemini, Antigravity.</li>
              <li><b>Shell and git wrappers</b> attribute changes made by commands and scripts.</li>
              <li><b>You choose how much it watches</b>: agents only, agents and your terminal, or everything.</li>
            </ul>
            <div className="actions">
              <a className="btn primary" href={`${base}/install/cli/`}>Install the CLI</a>
              <a className="btn" href={`${base}/docs/commands/`}>All commands</a>
            </div>
          </div>
        </div>
      </Tabs.Content>

      <Tabs.Content value="app" className="tabpanel">
        <div className="pane">
          <Sub
            items={[
              { value: "timeline", label: "Timeline", node: <Shot src={s("app-timeline.png")} alt="The Tracewise desktop app: a timeline of changes with who made each one and why" /> },
              { value: "change", label: "A change", node: <Shot src={s("app-inspector.png")} alt="One change opened: the agent, the reason and the diff" /> },
              { value: "blame", label: "Line by line", node: <Shot src={s("app-blame.png")} alt="The Files tab: each line of a file with the agent that wrote it and the reason" /> },
            ]}
          />
          <div className="side">
            <ul className="points">
              <li><b>Live timeline</b> of every change, with its author and reason.</li>
              <li><b>Line by line</b>: who wrote each line, and why.</li>
              <li><b>Undo with a preview</b>, then redo if you change your mind.</li>
              <li><b>A menu-bar icon</b> shows whether Tracewise is recording, with start and stop for the watcher.</li>
            </ul>
            <p className="note">macOS disk image, preview. It offers to install the command line if it is missing.</p>
            <div className="actions">
              <a className="btn primary" href={`${base}/install/desktop/`}>Download for macOS</a>
              <a className="btn" href={`${base}/docs/desktop-app/`}>Desktop app guide</a>
            </div>
          </div>
        </div>
      </Tabs.Content>

      <Tabs.Content value="editors" className="tabpanel">
        <div className="pane">
          <Sub
            items={[
              { value: "zed", label: "Zed", node: <Shot src={s("editor-zed.png")} w={1600} h={868} alt="Zed with a popup asking why parser.rs changed, with buttons for Bug fix, Refactor and New feature" /> },
              { value: "vscode", label: "VS Code", node: <Shot src={s("editor-vscode.png")} w={1600} h={868} alt="VS Code showing parser.rs with the author and reason after each line" /> },
            ]}
          />
          <div className="side">
            <ul className="points">
              <li><b>Blame on the line</b> in VS Code (and Cursor, Windsurf, Antigravity), and on hover in Zed.</li>
              <li><b>Your saves are recorded</b> as yours, and say which editor they came from, without a background watcher.</li>
              <li><b>Asks why</b> after a save, if you want: a popup with one-click reasons, and your own words in a small tab. Small changes get an automatic reason.</li>
            </ul>
            <p className="note">Other editors work through <code>tracewise lsp</code>.</p>
            <div className="actions">
              <a className="btn primary" href={`${base}/install/vscode/`}>VS Code</a>
              <a className="btn primary" href={`${base}/install/zed/`}>Zed</a>
              <a className="btn" href={`${base}/docs/editors/`}>Editors guide</a>
            </div>
          </div>
        </div>
      </Tabs.Content>
    </Tabs.Root>
  );
}
