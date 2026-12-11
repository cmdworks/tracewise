//! Starts `tracewise lsp` for Zed, and offers `tracewise mcp` to Zed's agent. All the work is in that program: hover says why a
//! line changed, a save is recorded, and the agent says why it edits.
//!
//! The program is the one on the user's `PATH`. When there is none, the command line of the newest release is downloaded from
//! Tracewise's GitHub releases (the only thing this extension may download: see `capabilities` in extension.toml), checked
//! against the release's `.sha256`, and kept in the extension's own folder.
use std::fs;
use zed_extension_api::{self as zed, ContextServerId, LanguageServerId, LanguageServerInstallationStatus, Project, Result};

mod release;

const REPO: &str = "cmdworks/tracewise";
const INSTALL: &str = "Install it from https://github.com/cmdworks/tracewise#download, then restart Zed.";

struct Tracewise {
    /// The downloaded program, once found or fetched in this session.
    downloaded: Option<String>,
}

impl Tracewise {
    /// The program on the PATH, else one downloaded earlier, else a fresh download of the newest release.
    fn program(&mut self, id: &LanguageServerId, worktree: &zed::Worktree) -> Result<String> {
        if let Some(found) = worktree.which("tracewise") {
            return Ok(found);
        }
        if let Some(path) = self.downloaded.clone().filter(|p| fs::metadata(p).is_ok_and(|m| m.is_file())) {
            return Ok(path);
        }
        match self.download(id) {
            Ok(path) => {
                zed::set_language_server_installation_status(id, &LanguageServerInstallationStatus::None);
                self.downloaded = Some(path.clone());
                Ok(path)
            }
            // offline, or GitHub did not answer: a copy from an earlier session still works
            Err(_) if release::downloaded_program(".").is_some() => {
                zed::set_language_server_installation_status(id, &LanguageServerInstallationStatus::None);
                let rel = release::downloaded_program(".").unwrap_or_default();
                let path = std::env::current_dir().map(|d| d.join(rel).to_string_lossy().into_owned()).map_err(|e| e.to_string())?;
                self.downloaded = Some(path.clone());
                Ok(path)
            }
            Err(why) => {
                let message = format!("tracewise is not on your PATH and could not be downloaded ({why}). {INSTALL}");
                zed::set_language_server_installation_status(id, &LanguageServerInstallationStatus::Failed(message.clone()));
                Err(message)
            }
        }
    }

    fn download(&self, id: &LanguageServerId) -> Result<String> {
        let (os, arch) = zed::current_platform();
        let platform = release::platform(matches!(os, zed::Os::Mac), matches!(arch, zed::Architecture::Aarch64))
            .ok_or("Tracewise's command line is built for macOS only")?;
        zed::set_language_server_installation_status(id, &LanguageServerInstallationStatus::CheckingForUpdate);
        let latest = zed::latest_github_release(REPO, zed::GithubReleaseOptions { require_assets: true, pre_release: true })?;
        let version = latest.version.trim_start_matches('v').to_string();
        let names = release::Names::new(&version, platform);
        let dir = std::env::current_dir().map_err(|e| e.to_string())?;
        let program = dir.join(&names.program);
        if program.is_file() {
            return Ok(program.to_string_lossy().into_owned());
        }
        let url_of = |name: &str| latest.assets.iter().find(|a| a.name == name).map(|a| a.download_url.clone()).ok_or(format!("the release has no {name}"));
        let (archive_url, sum_url) = (url_of(&names.archive)?, url_of(&names.checksum)?);
        zed::set_language_server_installation_status(id, &LanguageServerInstallationStatus::Downloading);
        zed::download_file(&sum_url, &names.checksum, zed::DownloadedFileType::Uncompressed)?;
        zed::download_file(&archive_url, &names.archive, zed::DownloadedFileType::Uncompressed)?;
        let result = (|| {
            let expected = release::parse_sha256(&fs::read_to_string(&names.checksum).map_err(|e| e.to_string())?).ok_or("the checksum file is empty")?;
            let archive = fs::read(&names.archive).map_err(|e| e.to_string())?;
            if release::sha256_hex(&archive) != expected {
                return Err("the download does not match its checksum".to_string());
            }
            let bytes = release::program_from_archive(&archive)?;
            fs::create_dir_all(&names.dir).map_err(|e| e.to_string())?;
            fs::write(&names.program, bytes).map_err(|e| e.to_string())?;
            zed::make_file_executable(&names.program)?;
            Ok(())
        })();
        let _ = fs::remove_file(&names.checksum);
        let _ = fs::remove_file(&names.archive);
        result?;
        // older downloads are of no use once a newer one works
        if let Ok(entries) = fs::read_dir(".") {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with("tracewise-") && name != names.dir && e.path().is_dir() {
                    let _ = fs::remove_dir_all(e.path());
                }
            }
        }
        Ok(program.to_string_lossy().into_owned())
    }
}

impl zed::Extension for Tracewise {
    fn new() -> Self {
        Tracewise { downloaded: None }
    }

    fn language_server_command(&mut self, id: &LanguageServerId, worktree: &zed::Worktree) -> Result<zed::Command> {
        let command = self.program(id, worktree)?;
        Ok(zed::Command { command, args: vec!["lsp".to_string()], env: worktree.shell_env() })
    }

    /// Asks why after each save without any setting; `lsp.tracewise.initialization_options` in the user's settings overrides this.
    fn language_server_initialization_options(&mut self, _id: &LanguageServerId, _worktree: &zed::Worktree) -> Result<Option<zed::serde_json::Value>> {
        Ok(Some(zed::serde_json::json!({ "askWhy": true })))
    }

    /// Tracewise's MCP server for Zed's agent: it says why before it edits, and its edits are recorded as `zed`'s. There is no
    /// worktree here to search the PATH with, so a small shell looks in the usual places, then for the downloaded program.
    fn context_server_command(&mut self, id: &ContextServerId, project: &Project) -> Result<zed::Command> {
        let settings = zed::settings::ContextServerSettings::for_project(id.as_ref(), project).ok().and_then(|s| s.settings);
        let downloaded = self.downloaded.clone().or_else(|| release::downloaded_program(".").map(|p| {
            std::env::current_dir().map(|d| d.join(p).to_string_lossy().into_owned()).unwrap_or_default()
        }));
        Ok(zed::Command {
            command: "/bin/sh".to_string(),
            args: [vec!["-c".to_string(), release::FIND_AND_RUN_MCP.to_string(), "tracewise-mcp".to_string(), downloaded.unwrap_or_default()], release::mcp_args(settings.as_ref())].concat(),
            env: vec![],
        })
    }

    /// What Zed's "Configure" shows for the agent's server: there is nothing required, only two optional settings.
    fn context_server_configuration(&mut self, _id: &ContextServerId, _project: &Project) -> Result<Option<zed::ContextServerConfiguration>> {
        Ok(Some(zed::ContextServerConfiguration {
            installation_instructions: release::INSTRUCTIONS.to_string(),
            settings_schema: release::SETTINGS_SCHEMA.to_string(),
            default_settings: release::DEFAULT_SETTINGS.to_string(),
        }))
    }
}

zed::register_extension!(Tracewise);
