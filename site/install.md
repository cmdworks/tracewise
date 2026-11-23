---
title: Install
---

# Install

Tracewise is a command line with an optional desktop app and editor extensions. macOS works now; Linux and Windows are planned. Start with the one command unless you have a reason not to.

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

<Tabs :labels="['Apple silicon', 'Intel']">
<template #tab0>

[Download Tracewise 0.0.1-beta (arm64).dmg](https://github.com/cmdworks/tracewise/releases/download/v0.0.1-beta/tracewise-desktop-0.0.1-beta-macos-arm64.dmg)

</template>
<template #tab1>

[Download Tracewise 0.0.1-beta (x86_64).dmg](https://github.com/cmdworks/tracewise/releases/download/v0.0.1-beta/tracewise-desktop-0.0.1-beta-macos-x86_64.dmg)

</template>
</Tabs>

1. Open the disk image and drag **Tracewise** to **Applications**.
2. Run this once in a terminal, then open the app:

```bash
xattr -dr com.apple.quarantine /Applications/Tracewise.app
```

::: info Why this step is needed
macOS marks everything you download with a quarantine flag. Release builds are not signed with an Apple Developer ID or notarized yet, so with the flag still on, macOS says the app is "damaged" or from an unidentified developer and will not open it. The command removes only that flag, from this one app, and changes nothing else. Right-clicking the app and choosing **Open** works too.
:::

More in the [desktop app guide](./docs/desktop-app).

## Editor extensions

They call the command line, so install it first (see above). Pick your editor:

<Tabs :labels="['VS Code', 'Zed', 'Other editors']">
<template #tab0>

Works in VS Code and in editors built on it (Cursor, Windsurf, Antigravity). Marketplace publishing is pending, so install the file from the release.

1. Download [tracewise-vscode-0.0.1-beta.vsix](https://github.com/cmdworks/tracewise/releases/download/v0.0.1-beta/tracewise-vscode-0.0.1-beta.vsix).
2. Install it, either way:
   - **In the editor:** open the Extensions view, choose the **⋯** menu at its top, then **Install from VSIX…** and pick the file.
   - **From a terminal:**

     ```bash
     code --install-extension tracewise-vscode-0.0.1-beta.vsix
     ```

     Use `cursor`, `windsurf` or `antigravity` instead of `code` for those editors.
3. Open a project that has run `tracewise init`. Blame shows at the end of each line and a status bar item shows Tracewise is on.

If the program is not on your `PATH`, set `tracewise.path` in the editor settings. Other settings: `tracewise.recordSaves`, `tracewise.blame.enabled`.

</template>
<template #tab1>

The Zed extension is not in Zed's extension list yet, so install it as a dev extension, from the source on GitHub. Zed compiles it to WebAssembly itself, which needs Rust from [rustup](https://rustup.rs).

**From GitHub**

```bash
git clone https://github.com/cmdworks/tracewise
```

Then in Zed open the command palette, run **zed: install dev extension**, and choose the `editors/zed` folder of the clone.

**Or build the WebAssembly file yourself**

```bash
cd tracewise/editors/zed
rustup target add wasm32-wasip2
cargo build --release --target wasm32-wasip2
```

The result is `target/wasm32-wasip2/release/tracewise_zed.wasm`. This is the same build the project's checks run.

**Then set it up**

```bash
tracewise editors zed
```

It shows the task, key binding and settings for asking why after a save, and can write them for you. Hover any line in Zed to see who changed it and why.

</template>
<template #tab2>

Any editor that can run a language server works through Tracewise's own: point it at the command `tracewise lsp` for the languages you use. You get the same hover with who and why, and your saves are recorded.

</template>
</Tabs>

A change saved in an editor says which one (`you via Zed`). More in [editors](./docs/editors).

## Download by hand

Prefer to pick the file yourself? Take the archive for your Mac from [all downloads](#all-downloads), then:

```bash
tar -xzf tracewise-*-macos-arm64.tar.gz    # or x86_64 on an Intel Mac
cd tracewise-*-macos-arm64
xattr -dr com.apple.quarantine .
./tracewise setup
```

The `xattr` line removes macOS's quarantine flag from the downloaded files, for the same reason as the desktop app above: the builds are not notarized yet.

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

Editor extension: [tracewise-vscode-0.0.1-beta.vsix](https://github.com/cmdworks/tracewise/releases/download/v0.0.1-beta/tracewise-vscode-0.0.1-beta.vsix) for VS Code. Everything is on the [releases page](https://github.com/cmdworks/tracewise/releases). Each file has a `.sha256` next to it.
