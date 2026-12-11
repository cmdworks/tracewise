//! The parts of finding and fetching the command line that do not need Zed: names, checksums, the archive. Tested on the host.
use sha2::{Digest, Sha256};
use zed_extension_api::serde_json;
use std::io::Read;

/// Finds `tracewise` on the PATH (the one the language server uses too), then where `tracewise setup`, a manual install or
/// Homebrew put it, then the downloaded copy (`$1`), and runs `tracewise mcp` with the rest of the arguments. A copy too old to
/// have `mcp` is skipped. Zed starts the server without a worktree, so this is the only search.
///
/// With none, it answers Zed's first request (`initialize`, id 0) with an error that says what to do, instead of leaving Zed
/// to wait a minute for a reply that never comes.
pub const FIND_AND_RUN_MCP: &str = r#"downloaded="$1"; shift
for p in "$(command -v tracewise 2>/dev/null)" "$HOME/.local/bin/tracewise" "$HOME/.tracewise/bin/tracewise" /opt/homebrew/bin/tracewise /usr/local/bin/tracewise "$downloaded"; do
  if [ -n "$p" ] && [ -x "$p" ] && "$p" mcp --help >/dev/null 2>&1; then exec "$p" mcp "$@"; fi
done
msg="tracewise was not found, or is too old to have the mcp command: install it from https://github.com/cmdworks/tracewise#download"
echo "$msg" >&2
printf '{"jsonrpc":"2.0","id":0,"error":{"code":-32000,"message":"%s"}}\n' "$msg"
exit 1"#;

/// What Zed's settings may say about the agent's server (`context_servers.tracewise.settings`), with what is used when they are not set.
pub const DEFAULT_SETTINGS: &str = r#"{
  "agent": "zed",
  "settle_seconds": 30
}"#;

pub const SETTINGS_SCHEMA: &str = r#"{
  "type": "object",
  "properties": {
    "agent": { "type": "string", "description": "The name the agent's edits are recorded under", "default": "zed" },
    "settle_seconds": { "type": "integer", "minimum": 0, "description": "Seconds of quiet after which an edit the agent did not close with after_edit is closed for it (0: only when the server stops)", "default": 30 }
  }
}"#;

pub const INSTRUCTIONS: &str = "Nothing to set up. Zed's agent gets Tracewise's tools: it calls `before_edit` with one sentence saying why, \
edits, then `after_edit`, so `tracewise log` shows those edits as the agent's, with the reason.\n\n\
Tracewise itself comes from your PATH (`tracewise setup`), or the copy this extension downloads from Tracewise's GitHub release \
when it is missing. Install it from https://github.com/cmdworks/tracewise#download and run `tracewise init` in your project.\n\n\
Optional settings: `agent`, the name its edits are recorded under (default `zed`), and `settle_seconds`, how long an unfinished \
edit may stay open (default 30).";

/// The arguments for `tracewise mcp` from the settings: a missing or odd value falls back to the default.
pub fn mcp_args(settings: Option<&serde_json::Value>) -> Vec<String> {
    let agent = settings
        .and_then(|s| s.get("agent"))
        .and_then(serde_json::Value::as_str)
        .map(|a| a.trim())
        .filter(|a| !a.is_empty() && a.len() <= 40 && a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or("zed");
    let settle = settings.and_then(|s| s.get("settle_seconds")).and_then(serde_json::Value::as_u64).unwrap_or(30).min(86_400);
    vec!["--agent".into(), agent.into(), "--settle".into(), settle.to_string()]
}

/// The release's name for a platform: only macOS builds are published.
pub fn platform(is_mac: bool, is_arm: bool) -> Option<&'static str> {
    match (is_mac, is_arm) {
        (true, true) => Some("macos-arm64"),
        (true, false) => Some("macos-x86_64"),
        _ => None,
    }
}

/// The files of one release for one platform, as `scripts/package.sh` names them.
#[derive(Debug, PartialEq, Eq)]
pub struct Names {
    /// `tracewise-<version>-<platform>`: the folder inside the archive, and the folder the program is kept in here.
    pub dir: String,
    pub archive: String,
    pub checksum: String,
    /// `<dir>/tracewise`, relative to the extension's folder.
    pub program: String,
}

impl Names {
    pub fn new(version: &str, platform: &str) -> Names {
        let dir = format!("tracewise-{version}-{platform}");
        Names { archive: format!("{dir}.tar.gz"), checksum: format!("{dir}.tar.gz.sha256"), program: format!("{dir}/tracewise"), dir }
    }
}

/// The hash in a `shasum -a 256` line (`<hex>  <file>`), lower case; None when there is none.
pub fn parse_sha256(text: &str) -> Option<String> {
    let hex = text.split_whitespace().next()?.to_ascii_lowercase();
    (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some(hex)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The `tracewise` program out of a release archive (`<dir>/tracewise`). Only that one file is read: nothing in the archive is
/// written anywhere by name, so a strange path inside it can do no harm.
pub fn program_from_archive(archive: &[u8]) -> Result<Vec<u8>, String> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entry in tar.entries().map_err(|e| format!("not a release archive: {e}"))? {
        let mut entry = entry.map_err(|e| format!("not a release archive: {e}"))?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let parts: Vec<_> = path.components().collect();
        if parts.len() == 2 && path.file_name().is_some_and(|n| n == "tracewise") && entry.header().entry_type().is_file() {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            return Ok(bytes);
        }
    }
    Err("the archive has no tracewise program".to_string())
}

/// A program an earlier session downloaded into `dir` (relative path), the newest by name.
pub fn downloaded_program(dir: &str) -> Option<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("tracewise-"))
        .map(|n| format!("{n}/tracewise"))
        .filter(|p| std::path::Path::new(dir).join(p).is_file())
        .collect();
    found.sort();
    found.pop()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for (path, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, path, *data).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn settings_become_mcp_arguments_and_bad_values_fall_back() {
        use serde_json::json;
        assert_eq!(mcp_args(None), ["--agent", "zed", "--settle", "30"]);
        assert_eq!(mcp_args(Some(&json!({ "agent": "zed-pro", "settle_seconds": 5 }))), ["--agent", "zed-pro", "--settle", "5"]);
        assert_eq!(mcp_args(Some(&json!({ "agent": "rm -rf; x", "settle_seconds": -1 }))), ["--agent", "zed", "--settle", "30"]);
        let defaults: serde_json::Value = serde_json::from_str(DEFAULT_SETTINGS).unwrap();
        assert_eq!(mcp_args(Some(&defaults)), mcp_args(None), "the template says what is used anyway");
        let schema: serde_json::Value = serde_json::from_str(SETTINGS_SCHEMA).unwrap();
        assert!(schema["properties"]["agent"].is_object() && schema["properties"]["settle_seconds"].is_object());
    }

    #[test]
    fn names_follow_the_release_package() {
        let n = Names::new("0.0.2-beta", platform(true, true).unwrap());
        assert_eq!(n.archive, "tracewise-0.0.2-beta-macos-arm64.tar.gz");
        assert_eq!(n.checksum, "tracewise-0.0.2-beta-macos-arm64.tar.gz.sha256");
        assert_eq!(n.program, "tracewise-0.0.2-beta-macos-arm64/tracewise");
        assert_eq!(platform(true, false), Some("macos-x86_64"));
        assert_eq!(platform(false, true), None, "no Linux or Windows build to download");
    }

    #[test]
    fn checksums_are_read_from_a_shasum_line_and_compared_in_lower_case() {
        let hex = sha256_hex(b"abc");
        assert_eq!(hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(parse_sha256(&format!("{}  tracewise.tar.gz\n", hex.to_uppercase())), Some(hex));
        assert_eq!(parse_sha256(""), None);
        assert_eq!(parse_sha256("not-a-hash file"), None);
    }

    #[test]
    fn only_the_program_at_the_top_folder_is_taken_from_the_archive() {
        let good = archive(&[("tracewise-1-macos-arm64/README.md", b"readme"), ("tracewise-1-macos-arm64/tracewise", b"the program")]);
        assert_eq!(program_from_archive(&good).unwrap(), b"the program");
        let nested = archive(&[("a/b/tracewise", b"deep")]);
        assert!(program_from_archive(&nested).is_err(), "a program deeper down is not the release's");
        assert!(program_from_archive(b"not gzip").is_err());
    }

    #[test]
    fn an_earlier_download_is_found_by_its_folder() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().to_str().unwrap();
        assert_eq!(downloaded_program(dir), None);
        for v in ["0.0.1", "0.0.2"] {
            std::fs::create_dir_all(d.path().join(format!("tracewise-{v}-macos-arm64"))).unwrap();
        }
        std::fs::write(d.path().join("tracewise-0.0.1-macos-arm64/tracewise"), "").unwrap();
        assert_eq!(downloaded_program(dir).as_deref(), Some("tracewise-0.0.1-macos-arm64/tracewise"), "a folder without the program is skipped");
    }

    #[test]
    fn the_mcp_launcher_prefers_the_path_skips_a_copy_without_mcp_and_answers_zed_without_one() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let program = |dir: &str, body: &str| {
            let at = d.path().join(dir);
            std::fs::create_dir_all(&at).unwrap();
            let p = at.join("tracewise");
            std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        };
        let current = program("current", "echo \"current $*\"");
        // like the 0.4 copy `setup` once left in ~/.tracewise/bin: no `mcp` command
        program("home/.tracewise/bin", "case \"$1\" in mcp) echo \"unrecognized subcommand 'mcp'\" >&2; exit 2 ;; esac");
        let run = |path: &str, given: &str| {
            std::process::Command::new("/bin/sh")
                .args(["-c", FIND_AND_RUN_MCP, "tracewise-mcp", given, "--agent", "zed"])
                .env("HOME", d.path().join("home"))
                .env("PATH", path)
                .output()
                .unwrap()
        };
        let on_path = format!("{}:/usr/bin:/bin", current.parent().unwrap().display());
        let out = run(&on_path, "");
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "current mcp --agent zed", "the PATH comes first: {out:?}");
        if ["/opt/homebrew/bin/tracewise", "/usr/local/bin/tracewise"].iter().any(|p| std::path::Path::new(p).exists()) {
            return; // the rest assumes nothing is installed in the shared places
        }
        let out = run("/usr/bin:/bin", current.to_str().unwrap());
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "current mcp --agent zed", "the old copy is skipped for the downloaded one: {out:?}");
        let out = run("/usr/bin:/bin", "");
        assert!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("too old"), "{out:?}");
        let reply: serde_json::Value = serde_json::from_slice(&out.stdout).expect("a JSON-RPC answer, not silence");
        assert_eq!((reply["id"].as_i64(), reply["error"]["code"].as_i64()), (Some(0), Some(-32000)), "{reply}");
    }
}
