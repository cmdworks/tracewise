---
title: Install
---

# Install

Tracewise is a command line with an optional desktop app and editor extensions. macOS works now; Linux and Windows are planned. Pick the first option unless you have a reason not to.

## One command (recommended)

Downloads the newest release, checks it, then runs `tracewise setup`. Setup asks how much to watch (agents, balanced or full) and sets everything up. No `sudo`.

<InstallLine>Pre-releases are included while Tracewise is in beta.</InstallLine>

Then, in a project:

```bash
tracewise init
tracewise blame src/main.rs
```

See [getting started](./docs/getting-started) for what to do next.

## Desktop app

A live timeline, line-by-line blame, undo with a preview and a menu-bar icon that shows whether Tracewise is recording. It needs the command line (the app offers to install it on first start).

Download the disk image for your Mac from [all downloads](#all-downloads). Release builds are not notarized yet: drag it to Applications, then run `xattr -dr com.apple.quarantine /Applications/Tracewise.app` or right-click it and choose Open. More in the [desktop app guide](./docs/desktop-app).

## Editor extensions

They call the command line, so install it first.

| Editor | What you get | Get it |
|---|---|---|
| **VS Code**, Cursor, Windsurf, Antigravity | blame at the end of each line, a hover with the reason, a status bar item, your saves recorded, an optional "why?" box after a save | build the `.vsix` from [`editors/vscode`](https://github.com/cmdworks/tracewise/tree/main/editors/vscode) (marketplace publishing is pending) |
| **Zed** | hover with who and why, your saves recorded, a popup with one-click reasons after a save | `zed: install dev extension`, then pick [`editors/zed`](https://github.com/cmdworks/tracewise/tree/main/editors/zed) |
| **Any editor with language-server support** | the same hover and save recording | point it at `tracewise lsp` |

A change saved in an editor says which one (`you via Zed`). More in [editors](./docs/editors).

## Download by hand

Prefer to pick the file yourself? Take the archive for your Mac, then:

```bash
tar -xzf tracewise-*-macos-arm64.tar.gz    # or -x86_64 on an Intel Mac
cd tracewise-*-macos-arm64 && ./tracewise setup
```

If macOS blocks it, clear the download flag first: `xattr -dr com.apple.quarantine .`.

## From source

For developers. You need a recent Rust toolchain.

```bash
git clone https://github.com/cmdworks/tracewise && cd tracewise
cargo build --release
./target/release/tracewise setup
```

## All downloads

<!-- downloads:start -->

| OS | Command line (binary) | Desktop app (UI, with the menu bar) |
|---|---|---|
| **macOS, Apple silicon** | [tracewise-0.0.1-beta-macos-arm64.tar.gz](https://github.com/cmdworks/tracewise/releases/download/v0.0.1-beta/tracewise-0.0.1-beta-macos-arm64.tar.gz) | [Tracewise 0.0.1-beta (arm64).dmg](https://github.com/cmdworks/tracewise/releases/download/v0.0.1-beta/tracewise-desktop-0.0.1-beta-macos-arm64.dmg) (preview) |
| **macOS, Intel** | [tracewise-0.0.1-beta-macos-x86_64.tar.gz](https://github.com/cmdworks/tracewise/releases/download/v0.0.1-beta/tracewise-0.0.1-beta-macos-x86_64.tar.gz) | [Tracewise 0.0.1-beta (x86_64).dmg](https://github.com/cmdworks/tracewise/releases/download/v0.0.1-beta/tracewise-desktop-0.0.1-beta-macos-x86_64.dmg) (preview) |
| **Linux** | planned (build from source: `cargo build --release`) | planned |
| **Windows** | planned | planned |

<!-- downloads:end -->

Everything is on the [releases page](https://github.com/cmdworks/tracewise/releases). Each file has a `.sha256` next to it.
