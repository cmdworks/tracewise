//! What is on this machine, and which agents a project uses: the editors (VS Code, Cursor, Windsurf, Zed) and the coding agents
//! (Claude Code, Codex, Gemini, Antigravity, Cursor) that Tracewise can connect, and the choice of agents `tracewise init` makes
//! for one project. Looking is read-only and goes through a `Probe`, so tests point it at temporary folders.
use std::path::{Path, PathBuf};

/// Agents with hooks, in the order they are listed, and the folder in the home folder that shows one is installed.
pub(crate) const AGENTS: [(&str, &str, &str); 5] = [
    ("claude", "Claude Code", ".claude"),
    ("codex", "Codex", ".codex"),
    ("gemini", "Gemini CLI", ".gemini"),
    ("antigravity", "Antigravity", ".agents"),
    ("cursor", "Cursor", ".cursor"),
];

/// What shows a project uses an agent: folders and files it keeps in the project.
fn project_markers(agent: &str) -> &'static [&'static str] {
    match agent {
        "claude" => &[".claude", "CLAUDE.md"],
        "codex" => &[".codex"],
        "gemini" => &[".gemini", "GEMINI.md"],
        "antigravity" => &[".agents"],
        "cursor" => &[".cursor", ".cursorrules"],
        _ => &[],
    }
}

/// The agents this project already uses, judged by what is in it.
pub(crate) fn used_here(root: &Path) -> Vec<&'static str> {
    AGENTS.iter().filter(|(name, _, _)| project_markers(name).iter().any(|m| root.join(m).exists())).map(|(n, _, _)| *n).collect()
}

/// The agents installed for this person: their folder in the home folder exists.
pub(crate) fn installed_agents(home: &Path) -> Vec<&'static str> {
    if home.as_os_str().is_empty() {
        return Vec::new();
    }
    AGENTS.iter().filter(|(_, _, dir)| home.join(dir).is_dir()).map(|(n, _, _)| *n).collect()
}

/// Which agents `init` connects for a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The ones installed here that this project uses (Claude Code always: its hooks live in the home folder, not the project).
    Used,
    /// Every one that is installed.
    All,
    /// None: `tracewise agent install <name>` adds one later.
    Nothing,
    /// These, when installed.
    List(Vec<String>),
}

impl Choice {
    pub(crate) fn parse(text: &str) -> Result<Choice, String> {
        let text = text.trim().to_lowercase();
        match text.as_str() {
            "" | "used" => Ok(Choice::Used),
            "all" => Ok(Choice::All),
            "none" => Ok(Choice::Nothing),
            list => {
                let names: Vec<String> = list.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                match names.iter().find(|n| !AGENTS.iter().any(|(a, _, _)| a == n)) {
                    Some(bad) => {
                        Err(format!("unknown agent `{bad}`: use used, all, none, or a list of {}", AGENTS.map(|a| a.0).join(", ")))
                    }
                    None if names.is_empty() => Err("empty list".to_string()),
                    None => Ok(Choice::List(names)),
                }
            }
        }
    }

    pub(crate) fn describe(&self) -> String {
        match self {
            Choice::Used => "used".to_string(),
            Choice::All => "all".to_string(),
            Choice::Nothing => "none".to_string(),
            Choice::List(l) => l.join(","),
        }
    }
}

/// What a choice comes to for one project: the agents to connect, and those asked for by name but not installed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Selection {
    pub connect: Vec<&'static str>,
    pub missing: Vec<String>,
}

pub(crate) fn select(choice: &Choice, used: &[&str], installed: &[&str]) -> Selection {
    let mut missing = Vec::new();
    let wanted: Vec<&'static str> = match choice {
        Choice::Nothing => Vec::new(),
        Choice::All => installed.iter().filter_map(|i| AGENTS.iter().find(|a| a.0 == *i).map(|a| a.0)).collect(),
        Choice::Used => AGENTS.iter().map(|a| a.0).filter(|n| installed.contains(n) && (used.contains(n) || *n == "claude")).collect(),
        Choice::List(names) => {
            let mut out = Vec::new();
            for n in names {
                match AGENTS.iter().find(|a| a.0 == n) {
                    Some(a) if installed.contains(&a.0) => out.push(a.0),
                    _ => missing.push(n.clone()),
                }
            }
            out
        }
    };
    let connect = AGENTS.iter().map(|a| a.0).filter(|n| wanted.contains(n)).collect();
    Selection { connect, missing }
}

/// Where to look for programs and applications.
pub(crate) struct Probe {
    pub home: PathBuf,
    pub apps: Vec<PathBuf>,
    pub path: Vec<PathBuf>,
}

impl Probe {
    pub(crate) fn current() -> Probe {
        let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_default();
        let mut apps = vec![PathBuf::from("/Applications")];
        if !home.as_os_str().is_empty() {
            apps.push(home.join("Applications"));
        }
        let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        Probe { home, apps, path }
    }

    fn app(&self, name: &str) -> bool {
        self.apps.iter().any(|a| a.join(name).exists())
    }

    pub(crate) fn program(&self, name: &str) -> Option<PathBuf> {
        self.path.iter().map(|d| d.join(name)).find(|p| p.is_file())
    }

    fn home_has(&self, rel: &str) -> bool {
        !self.home.as_os_str().is_empty() && self.home.join(rel).exists()
    }

    /// Whether some entry of `dir` (in the home folder) starts with `prefix`.
    fn home_entry(&self, dir: &str, prefix: &str) -> bool {
        !self.home.as_os_str().is_empty()
            && std::fs::read_dir(self.home.join(dir))
                .is_ok_and(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with(prefix)))
    }
}

/// An editor found on this machine.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Editor {
    pub id: &'static str,
    pub label: &'static str,
    pub installed: bool,
    /// Tracewise's extension for it: `Some(true)` there, `Some(false)` not yet, `None` when there is no extension for it.
    pub extension: Option<bool>,
}

pub(crate) fn editors(p: &Probe) -> Vec<Editor> {
    let vscode_ext = p.home_entry(".vscode/extensions", "cmdworks.tracewise-");
    let zed_ext = p.home_has("Library/Application Support/Zed/extensions/installed/tracewise")
        || p.home_has(".local/share/zed/extensions/installed/tracewise");
    vec![
        Editor {
            id: "vscode",
            label: "VS Code",
            installed: p.app("Visual Studio Code.app") || p.program("code").is_some() || p.home_has(".vscode"),
            extension: Some(vscode_ext),
        },
        Editor {
            id: "cursor",
            label: "Cursor",
            installed: p.app("Cursor.app") || p.home_has(".cursor"),
            extension: p.home_entry(".cursor/extensions", "cmdworks.tracewise-").then_some(true).or(Some(false)),
        },
        Editor { id: "windsurf", label: "Windsurf", installed: p.app("Windsurf.app") || p.home_has(".codeium/windsurf"), extension: None },
        Editor {
            id: "zed",
            label: "Zed",
            installed: p.app("Zed.app") || p.program("zed").is_some() || p.home_has(".config/zed"),
            extension: Some(zed_ext),
        },
    ]
}

/// The `code` command of VS Code: on the PATH, or inside the application (where the "Install code command" step puts it when that was not done).
pub(crate) fn vscode_cli(p: &Probe) -> Option<PathBuf> {
    p.program("code")
        .or_else(|| p.apps.iter().map(|a| a.join("Visual Studio Code.app/Contents/Resources/app/bin/code")).find(|c| c.is_file()))
}

/// A packaged extension to install: the one given, else one next to the program or in `~/.tracewise/vsix`, the newest by name.
pub(crate) fn find_vsix(given: Option<&Path>, dirs: &[PathBuf]) -> Option<PathBuf> {
    if let Some(g) = given {
        return g.is_file().then(|| g.to_path_buf());
    }
    let mut found: Vec<PathBuf> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|rd| rd.flatten().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "vsix") && p.file_name().is_some_and(|n| n.to_string_lossy().contains("tracewise")))
        .collect();
    found.sort();
    found.pop()
}

/// What `tracewise setup` tells the person about their machine: the editors and agents found, and what each still needs.
pub(crate) fn print_found(p: &Probe) {
    use crate::ui::{paint, DIM, GREEN};
    let found = editors(p);
    let agents = installed_agents(&p.home);
    println!("\n  {}", paint(crate::ui::BOLD, "Found on this Mac"));
    for e in found.iter().filter(|e| e.installed) {
        let note = match e.extension {
            Some(true) => paint(GREEN, "extension installed"),
            Some(false) if e.id == "vscode" || e.id == "zed" => {
                paint(DIM, &format!("extension not installed yet: tracewise editors {} --apply", e.id))
            }
            Some(false) => paint(DIM, "uses the VS Code extension (install it in the editor)"),
            None => paint(DIM, "no extension; agents there connect through `tracewise agent mcp windsurf`"),
        };
        println!("    {:<12} {note}", e.label);
    }
    let names: Vec<&str> = AGENTS.iter().filter(|a| agents.contains(&a.0)).map(|a| a.1).collect();
    if !names.is_empty() {
        println!("    {:<12} {}", "Agents", names.join(", "));
        println!(
            "    {}",
            paint(DIM, "`tracewise init` connects Claude Code and only the agents a project uses; `--agents all` does all of them")
        );
    }
    if !found.iter().any(|e| e.installed) && names.is_empty() {
        println!("    {}", paint(DIM, "no editor or coding agent found: Tracewise still works from the terminal"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn dirs(root: &Path, names: &[&str]) {
        for n in names {
            fs::create_dir_all(root.join(n)).unwrap();
        }
    }

    #[test]
    fn a_project_uses_the_agents_whose_marks_are_in_it() {
        let d = tempfile::tempdir().unwrap();
        assert!(used_here(d.path()).is_empty());
        dirs(d.path(), &[".cursor", ".codex"]);
        fs::write(d.path().join("GEMINI.md"), "x").unwrap();
        assert_eq!(used_here(d.path()), ["codex", "gemini", "cursor"], "in the order the agents are listed");
    }

    #[test]
    fn an_agent_is_installed_when_its_home_folder_is_there() {
        let h = tempfile::tempdir().unwrap();
        dirs(h.path(), &[".claude", ".gemini"]);
        assert_eq!(installed_agents(h.path()), ["claude", "gemini"]);
        assert!(installed_agents(Path::new("")).is_empty());
    }

    #[test]
    fn choices_parse_and_say_what_is_wrong() {
        assert_eq!(Choice::parse("used"), Ok(Choice::Used));
        assert_eq!(Choice::parse(" ALL "), Ok(Choice::All));
        assert_eq!(Choice::parse("none"), Ok(Choice::Nothing));
        assert_eq!(Choice::parse("claude, cursor"), Ok(Choice::List(vec!["claude".into(), "cursor".into()])));
        assert!(Choice::parse("claude,emacs").unwrap_err().contains("unknown agent `emacs`"));
        assert!(Choice::parse(",").is_err());
        assert_eq!(Choice::List(vec!["claude".into(), "codex".into()]).describe(), "claude,codex");
    }

    #[test]
    fn used_connects_what_the_project_uses_and_claude_whose_hooks_are_not_in_the_project() {
        let installed = ["claude", "codex", "gemini", "cursor"];
        // nothing here uses an agent: only Claude Code (user hooks, no files in the project)
        assert_eq!(select(&Choice::Used, &[], &installed).connect, ["claude"]);
        // the project uses Cursor and Antigravity; Antigravity is not installed, so it is left out
        let s = select(&Choice::Used, &["antigravity", "cursor"], &installed);
        assert_eq!(s.connect, ["claude", "cursor"]);
        // Claude Code not installed: not connected either
        assert!(select(&Choice::Used, &["cursor"], &["cursor"]).connect == ["cursor"]);
    }

    #[test]
    fn all_none_and_a_list_are_what_they_say() {
        let installed = ["claude", "codex", "cursor"];
        assert_eq!(select(&Choice::All, &[], &installed).connect, ["claude", "codex", "cursor"]);
        assert!(select(&Choice::Nothing, &["cursor"], &installed).connect.is_empty());
        let s = select(&Choice::List(vec!["cursor".into(), "gemini".into()]), &[], &installed);
        assert_eq!(s, Selection { connect: vec!["cursor"], missing: vec!["gemini".to_string()] });
    }

    #[test]
    fn the_vscode_command_is_found_on_the_path_or_inside_the_application() {
        let apps = tempfile::tempdir().unwrap();
        let bin = apps.path().join("Visual Studio Code.app/Contents/Resources/app/bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("code"), "").unwrap();
        let p = Probe { home: PathBuf::new(), apps: vec![apps.path().to_path_buf()], path: vec![] };
        assert_eq!(vscode_cli(&p), Some(bin.join("code")));
        let none = Probe { home: PathBuf::new(), apps: vec![], path: vec![] };
        assert_eq!(vscode_cli(&none), None);
    }

    #[test]
    fn a_packaged_extension_is_the_one_given_or_the_newest_in_the_usual_places() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("tracewise-vscode-0.0.1-beta.vsix"), "a").unwrap();
        fs::write(d.path().join("tracewise-vscode-0.0.2-beta.vsix"), "b").unwrap();
        fs::write(d.path().join("other.vsix"), "c").unwrap();
        assert_eq!(find_vsix(None, &[d.path().to_path_buf()]), Some(d.path().join("tracewise-vscode-0.0.2-beta.vsix")));
        assert_eq!(find_vsix(Some(&d.path().join("other.vsix")), &[]), Some(d.path().join("other.vsix")));
        assert_eq!(
            find_vsix(Some(&d.path().join("missing.vsix")), &[d.path().to_path_buf()]),
            None,
            "a file that was named but is not there is not replaced by another"
        );
        assert_eq!(find_vsix(None, &[]), None);
    }

    #[test]
    fn editors_are_found_by_application_program_or_folder_and_their_extension_is_looked_for() {
        let h = tempfile::tempdir().unwrap();
        let apps = tempfile::tempdir().unwrap();
        dirs(apps.path(), &["Zed.app"]);
        dirs(h.path(), &[".vscode/extensions/cmdworks.tracewise-0.1.0"]);
        let probe = Probe { home: h.path().to_path_buf(), apps: vec![apps.path().to_path_buf()], path: vec![] };
        let found = editors(&probe);
        let zed = found.iter().find(|e| e.id == "zed").unwrap();
        assert!(zed.installed && zed.extension == Some(false));
        let code = found.iter().find(|e| e.id == "vscode").unwrap();
        assert!(code.installed && code.extension == Some(true), "the .vscode folder and the extension in it");
        assert!(!found.iter().find(|e| e.id == "windsurf").unwrap().installed);
        assert_eq!(found.iter().find(|e| e.id == "windsurf").unwrap().extension, None);
    }
}
