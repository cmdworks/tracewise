//! `tracewise agent mcp <name>`: connects an agent that lives in an editor and has no hooks (Cursor, Windsurf, Cline, Roo, Continue,
//! Copilot's agent mode, Zed's agent) through `tracewise mcp`. It prints what to add and, with `--write`, writes the files that
//! belong to the project (an MCP config and a short rules file). Files in your home folder are never written: it says where they
//! go. An existing file is merged into or appended to, never replaced.
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub(crate) struct Ide {
    /// What the person types.
    pub name: &'static str,
    pub label: &'static str,
    /// The name the agent has in the history.
    pub agent: &'static str,
    /// The MCP config inside the project, when the editor reads one there.
    pub project_mcp: Option<&'static str>,
    /// Where an MCP config that lives in the user's home goes, for the editors that have no project file.
    pub user_mcp: Option<&'static str>,
    /// The key the server goes under in that JSON file.
    pub key: &'static str,
    /// The rules file inside the project.
    pub rules: &'static str,
    /// Cursor's rules need front matter.
    pub front_matter: &'static str,
}

pub(crate) const IDES: [Ide; 7] = [
    Ide {
        name: "cursor",
        label: "Cursor",
        agent: "cursor",
        project_mcp: Some(".cursor/mcp.json"),
        user_mcp: Some("~/.cursor/mcp.json"),
        key: "mcpServers",
        rules: ".cursor/rules/tracewise.mdc",
        front_matter: "---\ndescription: Say why before editing files (Tracewise)\nalwaysApply: true\n---\n\n",
    },
    Ide {
        name: "vscode",
        label: "VS Code (Copilot agent mode)",
        agent: "copilot",
        project_mcp: Some(".vscode/mcp.json"),
        user_mcp: None,
        key: "servers",
        rules: ".github/copilot-instructions.md",
        front_matter: "",
    },
    Ide {
        name: "windsurf",
        label: "Windsurf",
        agent: "windsurf",
        project_mcp: None,
        user_mcp: Some("~/.codeium/windsurf/mcp_config.json"),
        key: "mcpServers",
        rules: ".windsurf/rules/tracewise.md",
        front_matter: "",
    },
    Ide {
        name: "cline",
        label: "Cline",
        agent: "cline",
        project_mcp: None,
        user_mcp: Some("cline_mcp_settings.json (Cline's MCP Servers panel, Configure)"),
        key: "mcpServers",
        rules: ".clinerules/tracewise.md",
        front_matter: "",
    },
    Ide {
        name: "roo",
        label: "Roo Code",
        agent: "roo",
        project_mcp: Some(".roo/mcp.json"),
        user_mcp: None,
        key: "mcpServers",
        rules: ".roo/rules/tracewise.md",
        front_matter: "",
    },
    Ide {
        name: "continue",
        label: "Continue",
        agent: "continue",
        project_mcp: None,
        user_mcp: Some(".continue/mcpServers/tracewise.yaml (in the project)"),
        key: "mcpServers",
        rules: ".continue/rules/tracewise.md",
        front_matter: "",
    },
    Ide {
        name: "zed",
        label: "Zed's agent",
        agent: "zed",
        project_mcp: None,
        user_mcp: Some("Zed settings.json, under context_servers"),
        key: "context_servers",
        rules: ".rules",
        front_matter: "",
    },
];

pub(crate) fn find(name: &str) -> Option<&'static Ide> {
    IDES.iter().find(|i| i.name == name)
}

pub(crate) const START: &str = "<!-- tracewise:start -->";
pub(crate) const END: &str = "<!-- tracewise:end -->";

/// The rules: short, because the agent reads them on every turn.
pub(crate) const RULES: &str = "## Tracewise\nBefore you edit files, call the Tracewise `before_edit` tool with the files and one sentence saying why. When you are done editing, call `after_edit`. To see who changed a line and why, use `why`, `blame` or `log`.";

fn server(ide: &Ide) -> Value {
    let args = json!(["mcp", "--agent", ide.agent]);
    match ide.name {
        "vscode" => json!({ "type": "stdio", "command": "tracewise", "args": args }),
        "zed" => json!({ "command": { "path": "tracewise", "args": args } }),
        _ => json!({ "command": "tracewise", "args": args }),
    }
}

/// The JSON to add for this editor: `{ "<key>": { "tracewise": { ... } } }`.
pub(crate) fn snippet(ide: &Ide) -> Value {
    json!({ ide.key: { "tracewise": server(ide) } })
}

/// `existing` with the Tracewise server added under the editor's key; every other setting and server stays. A file that is not
/// JSON (or has comments) is refused, not rewritten.
pub(crate) fn merge_config(existing: Option<&str>, ide: &Ide) -> Result<String, String> {
    let mut root: Value = match existing.map(str::trim).filter(|t| !t.is_empty()) {
        None => json!({}),
        Some(text) => serde_json::from_str(text).map_err(|e| format!("it is not plain JSON ({e}); add the server by hand"))?,
    };
    let obj = root.as_object_mut().ok_or("its top level is not an object; add the server by hand")?;
    let servers = obj.entry(ide.key).or_insert_with(|| json!({}));
    servers
        .as_object_mut()
        .ok_or_else(|| format!("`{}` is not an object; add the server by hand", ide.key))?
        .insert("tracewise".to_string(), server(ide));
    serde_json::to_string_pretty(&root).map(|s| s + "\n").map_err(|e| e.to_string())
}

/// The rules file's new content: the rules in a marked block, appended to what is there, or in place of an older block of ours.
pub(crate) fn merge_rules(existing: Option<&str>, ide: &Ide) -> String {
    let block = format!("{START}\n{RULES}\n{END}");
    match existing {
        None => format!("{}{block}\n", ide.front_matter),
        Some(text) => match (text.find(START), text.find(END)) {
            (Some(a), Some(b)) if a < b => format!("{}{block}{}", &text[..a], &text[b + END.len()..]),
            _ => format!(
                "{}{}{block}\n",
                text,
                if text.is_empty() || text.ends_with("\n\n") {
                    ""
                } else if text.ends_with('\n') {
                    "\n"
                } else {
                    "\n\n"
                }
            ),
        },
    }
}

/// Continue reads one YAML file per server.
pub(crate) fn continue_yaml(ide: &Ide) -> String {
    format!("name: Tracewise\nversion: 0.0.1\nschema: v1\nmcpServers:\n  - name: tracewise\n    command: tracewise\n    args: [\"mcp\", \"--agent\", \"{}\"]\n", ide.agent)
}

/// What `--write` did, one line per file.
pub(crate) fn write_project_files(root: &Path, ide: &Ide) -> Result<Vec<String>, String> {
    let mut done = Vec::new();
    let write = |rel: &str, content: String| -> Result<(), String> {
        let path = root.join(rel);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{rel}: {e}"))?;
        }
        fs::write(&path, content).map_err(|e| format!("{rel}: {e}"))
    };
    if let Some(rel) = ide.project_mcp {
        let existing = fs::read_to_string(root.join(rel)).ok();
        let merged = merge_config(existing.as_deref(), ide).map_err(|e| format!("{rel}: {e}"))?;
        write(rel, merged)?;
        done.push(format!("{rel}: the tracewise server"));
    } else if ide.name == "continue" {
        write(".continue/mcpServers/tracewise.yaml", continue_yaml(ide))?;
        done.push(".continue/mcpServers/tracewise.yaml: the tracewise server".to_string());
    }
    let existing = fs::read_to_string(root.join(ide.rules)).ok();
    write(ide.rules, merge_rules(existing.as_deref(), ide))?;
    done.push(format!("{}: the rules", ide.rules));
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_editor_gets_its_own_shape_and_the_agent_name_in_the_history() {
        let cursor = snippet(find("cursor").unwrap());
        assert_eq!(cursor["mcpServers"]["tracewise"]["args"], json!(["mcp", "--agent", "cursor"]));
        let vscode = snippet(find("vscode").unwrap());
        assert_eq!(vscode["servers"]["tracewise"]["type"], "stdio");
        assert_eq!(vscode["servers"]["tracewise"]["args"][2], "copilot", "Copilot's agent mode is named copilot");
        assert_eq!(snippet(find("zed").unwrap())["context_servers"]["tracewise"]["command"]["path"], "tracewise");
        assert!(find("emacs").is_none());
    }

    #[test]
    fn merging_keeps_everything_else_and_replaces_only_our_server() {
        let cursor = find("cursor").unwrap();
        let existing = r#"{ "mcpServers": { "github": { "command": "gh-mcp" }, "tracewise": { "command": "old" } }, "other": 1 }"#;
        let merged: Value = serde_json::from_str(&merge_config(Some(existing), cursor).unwrap()).unwrap();
        assert_eq!(merged["mcpServers"]["github"]["command"], "gh-mcp");
        assert_eq!(merged["mcpServers"]["tracewise"]["command"], "tracewise");
        assert_eq!(merged["other"], 1);
        let fresh: Value = serde_json::from_str(&merge_config(None, cursor).unwrap()).unwrap();
        assert!(fresh["mcpServers"]["tracewise"].is_object());
        assert!(merge_config(Some("// a comment\n{}"), cursor).is_err(), "a file that is not plain JSON is not rewritten");
        assert!(merge_config(Some("[]"), cursor).is_err());
        assert!(merge_config(Some(r#"{"mcpServers": 3}"#), cursor).is_err());
    }

    #[test]
    fn rules_are_added_as_a_marked_block_and_updated_in_place() {
        let cursor = find("cursor").unwrap();
        let fresh = merge_rules(None, cursor);
        assert!(fresh.starts_with("---\n") && fresh.contains("alwaysApply: true") && fresh.contains(START) && fresh.contains(RULES));
        let windsurf = find("windsurf").unwrap();
        let appended = merge_rules(Some("# Project rules\nBe kind."), windsurf);
        assert!(
            appended.starts_with("# Project rules\nBe kind.\n\n<!-- tracewise:start -->") && appended.ends_with("<!-- tracewise:end -->\n"),
            "{appended}"
        );
        let again = merge_rules(Some(&appended), windsurf);
        assert_eq!(again, appended, "running it again changes nothing");
        let old = format!("before\n{START}\nOLD RULES\n{END}\nafter\n");
        let updated = merge_rules(Some(&old), windsurf);
        assert!(
            updated.contains(RULES) && !updated.contains("OLD RULES") && updated.starts_with("before\n") && updated.ends_with("\nafter\n")
        );
    }

    #[test]
    fn the_rules_are_short_because_the_agent_reads_them_every_turn() {
        assert!(RULES.len() < 320, "{} bytes", RULES.len());
    }

    #[test]
    fn writing_creates_the_project_files_and_never_replaces_what_is_there() {
        let dir = std::env::temp_dir().join(format!("tracewise-ide-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".cursor")).unwrap();
        fs::write(dir.join(".cursor/mcp.json"), r#"{"mcpServers":{"keep":{"command":"x"}}}"#).unwrap();
        let done = write_project_files(&dir, find("cursor").unwrap()).unwrap();
        assert_eq!(done.len(), 2);
        let mcp: Value = serde_json::from_str(&fs::read_to_string(dir.join(".cursor/mcp.json")).unwrap()).unwrap();
        assert!(mcp["mcpServers"]["keep"].is_object() && mcp["mcpServers"]["tracewise"].is_object());
        assert!(fs::read_to_string(dir.join(".cursor/rules/tracewise.mdc")).unwrap().contains("before_edit"));
        // continue: one YAML file; windsurf: rules only (its MCP config is in the home folder)
        let c = write_project_files(&dir, find("continue").unwrap()).unwrap();
        assert!(
            c[0].contains("tracewise.yaml")
                && fs::read_to_string(dir.join(".continue/mcpServers/tracewise.yaml")).unwrap().contains("\"cursor\"") == false
        );
        let w = write_project_files(&dir, find("windsurf").unwrap()).unwrap();
        assert_eq!(w.len(), 1, "{w:?}");
        fs::write(dir.join(".vscode-bad.json"), "x").ok();
        fs::create_dir_all(dir.join(".vscode")).unwrap();
        fs::write(dir.join(".vscode/mcp.json"), "{ not json").unwrap();
        assert!(write_project_files(&dir, find("vscode").unwrap()).unwrap_err().contains("not plain JSON"));
        assert_eq!(fs::read_to_string(dir.join(".vscode/mcp.json")).unwrap(), "{ not json", "a bad file is left as it was");
        let _ = fs::remove_dir_all(&dir);
    }
}
