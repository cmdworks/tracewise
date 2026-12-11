# Agents in an editor

Claude Code, Codex, Gemini, Antigravity and Cursor have hooks: Tracewise is told before and after each edit, so their changes are attributed to them. Other agents that live inside an editor (Windsurf, Cline, Roo Code, Continue, Copilot's agent mode, Zed's agent) have no hooks. They write files through the editor, and an editor extension that records saves would call such a change yours.

`tracewise mcp` fixes that. It is an [MCP](https://modelcontextprotocol.io) server the editor starts for the agent. The agent calls five small tools:

| Tool | What it does |
|---|---|
| `before_edit(files, why)` | call before editing: records the reason and opens an edit window for this agent |
| `after_edit(files)` | call when done: records the changes as the agent's, exactly, with the reason it gave |
| `why(path, line)` | why a line changed, and who changed it |
| `blame(path)` | who changed the lines of a file: one short line per run of changed lines |
| `log(path?, limit?)` | recent changes, newest first, one line each |

What `before_edit` and `after_edit` record is what a hook would have recorded: the agent's name, `exact`, with its reason. While the window is open, a save that the editor reports is not recorded as yours (it is the agent's or unclear), and the VS Code extension does not ask you why.

An agent that forgets `after_edit` is covered: `before_edit` tells it to call it, and if it never does, the server records the task for the agent after 30 seconds without a call, when the agent starts another task, and when the editor closes the server. If something else recorded those files in the meantime (a read of the history, an editor's save) and could not tell who wrote them, they are claimed for the agent when it reports (or is settled) and get the reason it declared; that attribution is `likely`, not `exact`, because a person could also have touched the file.

## Connect an editor

```bash
tracewise agent mcp cursor            # prints what to add, and the rules for the agent
tracewise agent mcp cursor --write    # writes the project's MCP config and rules file
```

Editors: `cursor`, `vscode` (Copilot agent mode), `windsurf`, `cline`, `roo`, `continue`, `zed`. `--write` only touches files inside the project, merges into an existing MCP config (every other server stays) and refuses a file that is not plain JSON. Editors whose config lives in your home folder (Windsurf, Cline, Zed) are told where it goes, and Tracewise does not write there.

| Editor | MCP config | Rules file | Appears as |
|---|---|---|---|
| Cursor | `.cursor/mcp.json` | `.cursor/rules/tracewise.mdc` | `cursor` |
| VS Code, Copilot | `.vscode/mcp.json` | `.github/copilot-instructions.md` | `copilot` |
| Windsurf | `~/.codeium/windsurf/mcp_config.json` | `.windsurf/rules/tracewise.md` | `windsurf` |
| Cline | its MCP Servers panel | `.clinerules/tracewise.md` | `cline` |
| Roo Code | `.roo/mcp.json` | `.roo/rules/tracewise.md` | `roo` |
| Continue | `.continue/mcpServers/tracewise.yaml` | `.continue/rules/tracewise.md` | `continue` |
| Zed | nothing to do: the Tracewise extension for Zed provides the server (or `settings.json`, `context_servers`, without it) | `.rules` (optional: the server sends the same instructions at start) | `zed` |

The rules file is short on purpose (the agent reads it every turn): it tells the agent to call `before_edit` before editing and `after_edit` when done.

## What is exact and what is not

- **Exact:** the agent called `before_edit` and `after_edit`, and nothing else recorded the files first. The change is the agent's, with its reason.
- **Likely, claimed:** the same, but something else recorded the files while the task was open. They are the agent's with its reason, marked `likely`.
- **Likely:** the agent forgot, or the editor has no MCP. The change is recorded from the editor's save or the catch-up scan and may say it is yours. An agent that ignores its rules file cannot be forced to follow it.
- The agent's name is the one in the config (`--agent`); a client cannot choose another one for a running server.

Every answer from the tools is cut to a few lines. They run this same program (`tracewise -C <folder> blame <file> --json` and so on), so what they say is what the [JSON output](json.md) documents.
