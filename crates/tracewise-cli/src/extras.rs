//! The editor extensions that come with each release (the VS Code `.vsix`, the Zed extension archive): found next to the program,
//! else downloaded from the release of the same version, checked against its `.sha256`, and installed into the editor.
use std::path::{Path, PathBuf};
use std::process::Command;

const RELEASES: &str = "https://github.com/cmdworks/tracewise/releases/download";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Vscode,
    Zed,
}

impl Kind {
    pub(crate) fn file(self, version: &str) -> String {
        match self {
            Kind::Vscode => format!("tracewise-vscode-{version}.vsix"),
            Kind::Zed => format!("tracewise-zed-{version}.tar.gz"),
        }
    }
}

/// The folder the release files are downloaded to.
pub(crate) fn cache_dir() -> PathBuf {
    tracewise_core::get_tracewise_home().join("editors")
}

/// Where a file of this release is looked for before downloading: next to the program, then the download folder.
pub(crate) fn local_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .into_iter()
        .collect();
    dirs.push(cache_dir());
    dirs
}

/// Where release files are downloaded from: this version's release (`TRACEWISE_RELEASE_URL` replaces the folder, for mirrors and tests).
pub(crate) fn release_base(version: &str) -> String {
    match std::env::var("TRACEWISE_RELEASE_URL") {
        Ok(u) if !u.is_empty() => u.trim_end_matches('/').to_string(),
        _ => format!("{RELEASES}/v{version}"),
    }
}

fn sha256(file: &Path) -> Result<String, String> {
    let out = Command::new("shasum").args(["-a", "256"]).arg(file).output().map_err(|e| format!("cannot run shasum: {e}"))?;
    if !out.status.success() {
        return Err("shasum failed".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).split_whitespace().next().unwrap_or_default().to_string())
}

fn curl(url: &str, to: &Path) -> Result<(), String> {
    let s = Command::new("curl")
        .args(["-fsL", "--connect-timeout", "10", "--max-time", "180", "-o"])
        .arg(to)
        .arg(url)
        .status()
        .map_err(|e| format!("cannot run curl: {e}"))?;
    s.success().then_some(()).ok_or_else(|| format!("could not download {url}"))
}

/// The file of this release: one already in `dirs`, else downloaded from `base` into `cache` after its checksum is checked.
pub(crate) fn fetch(kind: Kind, version: &str, dirs: &[PathBuf], base: &str, cache: &Path) -> Result<PathBuf, String> {
    let name = kind.file(version);
    if let Some(found) = dirs.iter().map(|d| d.join(&name)).find(|p| p.is_file()) {
        return Ok(found);
    }
    std::fs::create_dir_all(cache).map_err(|e| format!("cannot create {}: {e}", cache.display()))?;
    let (part, sum_part) = (cache.join(format!("{name}.part")), cache.join(format!("{name}.sha256.part")));
    let result = (|| {
        curl(&format!("{base}/{name}"), &part)?;
        curl(&format!("{base}/{name}.sha256"), &sum_part)?;
        let expected =
            std::fs::read_to_string(&sum_part).map_err(|e| e.to_string())?.split_whitespace().next().unwrap_or_default().to_string();
        let actual = sha256(&part)?;
        if expected.is_empty() || expected != actual {
            return Err(format!("{name} does not match its checksum, so it was not used"));
        }
        let dest = cache.join(&name);
        std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
        Ok(dest)
    })();
    let _ = std::fs::remove_file(&part);
    let _ = std::fs::remove_file(&sum_part);
    result
}

/// Where Zed keeps installed extensions.
pub(crate) fn zed_extensions_dir(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Zed/extensions/installed")
}

/// Unpacks the Zed extension archive as Zed's installed extension `tracewise`, replacing an older copy.
pub(crate) fn install_zed(archive: &Path, home: &Path) -> Result<PathBuf, String> {
    let dest = zed_extensions_dir(home).join("tracewise");
    let staged = zed_extensions_dir(home).join(".tracewise-new");
    if dest.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("a dev extension is linked there (from `zed: install dev extension`); remove it in Zed first".into());
    }
    let _ = std::fs::remove_dir_all(&staged);
    std::fs::create_dir_all(&staged).map_err(|e| format!("cannot create {}: {e}", staged.display()))?;
    let unpacked =
        Command::new("tar").arg("-xzf").arg(archive).arg("-C").arg(&staged).status().map_err(|e| format!("cannot run tar: {e}"))?;
    if !unpacked.success() || !staged.join("extension.wasm").is_file() || !staged.join("extension.toml").is_file() {
        let _ = std::fs::remove_dir_all(&staged);
        return Err("the Zed archive is not a complete extension".into());
    }
    // the old copy is only moved aside until the new one is in place
    let old = zed_extensions_dir(home).join(".tracewise-old");
    let _ = std::fs::remove_dir_all(&old);
    let had_old = std::fs::rename(&dest, &old).is_ok();
    if let Err(e) = std::fs::rename(&staged, &dest) {
        if had_old {
            let _ = std::fs::rename(&old, &dest);
        }
        let _ = std::fs::remove_dir_all(&staged);
        return Err(format!("cannot install into {}: {e}", dest.display()));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(dest)
}

/// Installs the VS Code extension with the editor's own `code` command.
pub(crate) fn install_vscode(cli: &Path, vsix: &Path) -> Result<(), String> {
    let out = Command::new(cli)
        .arg("--install-extension")
        .arg(vsix)
        .arg("--force")
        .output()
        .map_err(|e| format!("could not run {}: {e}", cli.display()))?;
    out.status.success().then_some(()).ok_or_else(|| format!("`code` stopped with {}", out.status))
}

/// What `setup` does about the editors it finds: installs the extension where it is missing. One line per editor.
pub(crate) fn install_found(p: &crate::detect::Probe) -> Vec<String> {
    let version = env!("CARGO_PKG_VERSION");
    install_found_with(p, version, &local_dirs(), &release_base(version), &cache_dir())
}

fn install_found_with(p: &crate::detect::Probe, version: &str, dirs: &[PathBuf], base: &str, cache: &Path) -> Vec<String> {
    use crate::detect::{editors, vscode_cli};
    let mut notes = Vec::new();
    for e in editors(p).into_iter().filter(|e| e.installed && e.extension == Some(false)) {
        match e.id {
            "vscode" => {
                let Some(cli) = vscode_cli(p) else {
                    notes.push("VS Code: its `code` command is missing (Command Palette: Shell Command: Install 'code' command in PATH), then `tracewise editors vscode --apply`".to_string());
                    continue;
                };
                notes.push(match fetch(Kind::Vscode, version, dirs, base, cache).and_then(|f| install_vscode(&cli, &f)) {
                    Ok(()) => "VS Code: Tracewise extension installed (reload the window)".to_string(),
                    Err(why) => format!("VS Code: extension not installed ({why}); try `tracewise editors vscode --apply` later"),
                });
            }
            "zed" => {
                notes.push(match fetch(Kind::Zed, version, dirs, base, cache).and_then(|f| install_zed(&f, &p.home)) {
                    Ok(_) => "Zed: Tracewise extension installed (restart Zed)".to_string(),
                    Err(why) => format!("Zed: extension not installed ({why}); try `tracewise editors zed --apply` later"),
                });
            }
            _ => {}
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn archive(dir: &Path, name: &str, files: &[&str]) -> PathBuf {
        let src = dir.join("src");
        fs::create_dir_all(&src).unwrap();
        for f in files {
            fs::write(src.join(f), "x").unwrap();
        }
        let out = dir.join(name);
        assert!(Command::new("tar").arg("-czf").arg(&out).arg("-C").arg(&src).args(files).status().unwrap().success());
        out
    }

    #[test]
    fn a_release_file_next_to_the_program_is_used_without_downloading() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("tracewise-vscode-1.2.3.vsix"), "v").unwrap();
        let got = fetch(Kind::Vscode, "1.2.3", &[d.path().to_path_buf()], "file:///nowhere", &d.path().join("cache")).unwrap();
        assert_eq!(got, d.path().join("tracewise-vscode-1.2.3.vsix"));
    }

    #[test]
    fn a_download_is_kept_only_when_its_checksum_matches() {
        let d = tempfile::tempdir().unwrap();
        let rel = d.path().join("release");
        fs::create_dir_all(&rel).unwrap();
        fs::write(rel.join("tracewise-vscode-9.9.9.vsix"), "the extension").unwrap();
        let sum = sha256(&rel.join("tracewise-vscode-9.9.9.vsix")).unwrap();
        fs::write(rel.join("tracewise-vscode-9.9.9.vsix.sha256"), format!("{sum}  tracewise-vscode-9.9.9.vsix\n")).unwrap();
        let (base, cache) = (format!("file://{}", rel.display()), d.path().join("cache"));
        let got = fetch(Kind::Vscode, "9.9.9", &[], &base, &cache).unwrap();
        assert_eq!(fs::read_to_string(got).unwrap(), "the extension");
        fs::write(rel.join("tracewise-vscode-9.9.9.vsix.sha256"), "0000  tracewise-vscode-9.9.9.vsix\n").unwrap();
        fs::remove_dir_all(&cache).unwrap();
        let err = fetch(Kind::Vscode, "9.9.9", &[], &base, &cache).unwrap_err();
        assert!(err.contains("checksum"), "{err}");
        assert!(!cache.join("tracewise-vscode-9.9.9.vsix").exists(), "a file that fails its checksum is not kept");
        assert!(fetch(Kind::Zed, "9.9.9", &[], &base, &cache).is_err(), "a file that is not in the release is an error, not a panic");
    }

    #[test]
    fn the_zed_archive_becomes_the_installed_extension_and_replaces_an_old_one() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let old = zed_extensions_dir(&home).join("tracewise");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("stale"), "").unwrap();
        let ok = archive(d.path(), "zed.tar.gz", &["extension.toml", "extension.wasm"]);
        let dest = install_zed(&ok, &home).unwrap();
        assert!(dest.join("extension.wasm").is_file() && dest.join("extension.toml").is_file());
        assert!(!dest.join("stale").exists());
        assert!(!zed_extensions_dir(&home).join(".tracewise-new").exists());
        assert!(!zed_extensions_dir(&home).join(".tracewise-old").exists());
        let bad = archive(&d.path().join("b"), "bad.tar.gz", &["extension.toml"]);
        assert!(install_zed(&bad, &home).is_err());
        assert!(dest.join("extension.wasm").is_file(), "a bad archive leaves the installed extension alone");
        let (linked, target) = (d.path().join("linked"), d.path().join("dev"));
        fs::create_dir_all(&target).unwrap();
        fs::create_dir_all(zed_extensions_dir(&linked)).unwrap();
        std::os::unix::fs::symlink(&target, zed_extensions_dir(&linked).join("tracewise")).unwrap();
        assert!(install_zed(&ok, &linked).unwrap_err().contains("dev extension"), "a dev extension is not replaced");
        assert!(target.is_dir());
    }

    /// A machine with Zed and VS Code (with its `code` command, a stand-in that logs what it is asked) and neither extension.
    fn machine(d: &Path) -> (crate::detect::Probe, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let (home, apps, bin) = (d.join("home"), d.join("Applications"), d.join("bin"));
        for dir in [&home, &apps.join("Zed.app"), &apps.join("Visual Studio Code.app"), &bin] {
            fs::create_dir_all(dir).unwrap();
        }
        let log = d.join("code.log");
        fs::write(bin.join("code"), format!("#!/bin/sh\necho \"$@\" >> '{}'\n", log.display())).unwrap();
        fs::set_permissions(bin.join("code"), fs::Permissions::from_mode(0o755)).unwrap();
        (crate::detect::Probe { home, apps: vec![apps], path: vec![bin] }, log)
    }

    #[test]
    fn offline_setup_says_what_was_not_installed_and_leaves_nothing_behind() {
        let d = tempfile::tempdir().unwrap();
        let (probe, log) = machine(d.path());
        let cache = d.path().join("cache");
        let started = std::time::Instant::now();
        // nothing listens on port 9: refused at once, as with no network
        let notes = install_found_with(&probe, "1.0.0", &[], "http://127.0.0.1:9/release", &cache);
        assert!(started.elapsed() < std::time::Duration::from_secs(30), "an offline setup is not held up: {:?}", started.elapsed());
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes.iter().all(|n| n.contains("not installed") && n.contains("--apply")), "{notes:?}");
        assert!(!log.exists(), "`code` is not run without a file");
        assert!(!zed_extensions_dir(&probe.home).join("tracewise").exists());
        assert_eq!(fs::read_dir(&cache).map(|r| r.count()).unwrap_or(0), 0, "no partial downloads are kept");
    }

    #[test]
    fn with_the_files_at_hand_setup_installs_both_and_a_second_run_does_nothing() {
        let d = tempfile::tempdir().unwrap();
        let (probe, log) = machine(d.path());
        let files = d.path().join("dist");
        fs::create_dir_all(&files).unwrap();
        fs::write(files.join("tracewise-vscode-1.0.0.vsix"), "v").unwrap();
        let zed = archive(&d.path().join("z"), "z.tar.gz", &["extension.toml", "extension.wasm"]);
        fs::rename(zed, files.join("tracewise-zed-1.0.0.tar.gz")).unwrap();
        let notes =
            install_found_with(&probe, "1.0.0", std::slice::from_ref(&files), "http://127.0.0.1:9/release", &d.path().join("cache"));
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes.iter().all(|n| n.contains("installed (")), "{notes:?}");
        let asked = fs::read_to_string(&log).unwrap();
        assert!(asked.contains("--install-extension") && asked.contains("tracewise-vscode-1.0.0.vsix"), "{asked}");
        assert!(zed_extensions_dir(&probe.home).join("tracewise/extension.wasm").is_file());
        // VS Code says the extension is there by its folder; make it so, as `code` would have
        fs::create_dir_all(probe.home.join(".vscode/extensions/cmdworks.tracewise-1.0.0")).unwrap();
        assert!(
            install_found_with(&probe, "1.0.0", &[files], "http://127.0.0.1:9/release", &d.path().join("cache")).is_empty(),
            "nothing left to do"
        );
    }

    #[test]
    fn vscode_without_its_code_command_gets_the_way_to_add_it() {
        let d = tempfile::tempdir().unwrap();
        let (mut probe, _) = machine(d.path());
        probe.path.clear();
        fs::remove_dir_all(probe.apps[0].join("Zed.app")).unwrap();
        let notes = install_found_with(&probe, "1.0.0", &[], "http://127.0.0.1:9/release", &d.path().join("cache"));
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("Install 'code' command in PATH"), "{notes:?}");
    }

    #[test]
    fn a_failing_code_command_is_reported_not_hidden() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let cli = d.path().join("code");
        fs::write(&cli, "#!/bin/sh\nexit 3\n").unwrap();
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
        let err = install_vscode(&cli, &d.path().join("x.vsix")).unwrap_err();
        assert!(err.contains("stopped"), "{err}");
    }
}
