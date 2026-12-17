# Sweep

A lightweight disk cleaner for **macOS** and **Windows**, built with Tauri 2 (Rust backend, React + TypeScript UI). Installers come out around 5–10 MB.

## Features

| Tab | What it does |
| --- | --- |
| **Temp & cache** | Finds system temp files, app caches, logs, crash dumps, browser caches (Chrome, Edge, Brave, Firefox) and Xcode DerivedData. |
| **Large files** | Lists your biggest files, filtered by size and by how long since they were last changed. |
| **Duplicates** | Finds exact copies by content (size → first 64 KB → full BLAKE3 hash). It keeps the oldest copy by default. |
| **Startup apps** | Shows what launches at login and lets you turn items off or on. |

## Safety design

- **Nothing is permanently deleted.** Everything goes to the Trash / Recycle Bin, so you can restore it.
- **The UI can't send arbitrary paths to delete.** Temp/cache cleaning sends only category ids, and the backend works out the folders itself. You can only trash files that a scan in the same session returned (an allowlist in Rust state).
- **Temp folders:** only items untouched for 24+ hours are cleaned, so running apps keep their working files.
- **Apple system caches** (`com.apple.*`) are left alone on macOS.
- **Scans skip** app-data folders (`Library`, `AppData`), hidden folders, `node_modules`, symlinks and **cloud placeholders** (OneDrive online-only files, iCloud evicted files), so a scan never starts a download.
- **Hard links** aren't reported as duplicates (macOS).
- **Duplicates:** you can't select every copy in a group. At least one copy always stays.
- **Startup apps are disabled, not deleted.** Windows uses the same `StartupApproved` registry flags as Task Manager. macOS uses `launchctl disable`. System-wide items (HKLM, `/Library/LaunchAgents|Daemons`) are shown but are read-only.

## Run it locally

Prerequisites: [Node 18+](https://nodejs.org), [Rust](https://rustup.rs), plus the platform tools:
- **Windows:** Microsoft C++ Build Tools ("Desktop development with C++"). WebView2 is already on Windows 10/11.
- **macOS:** `xcode-select --install`

```bash
npm install
npm run tauri dev      # dev mode with hot reload
npm run tauri build    # installers in src-tauri/target/release/bundle/
cargo test --manifest-path src-tauri/Cargo.toml   # backend tests
```

## Build installers in the cloud (no Windows or Mac needed)

Push the repo to GitHub. `.github/workflows/build.yml` builds:
- Windows `.msi` and `.exe` installers
- macOS `.dmg` for Apple Silicon and for Intel

Download them from the workflow run's **Artifacts**. If you push a tag like `v0.1.0`, the workflow also creates a draft Release.

**Unsigned builds** trigger a warning the first time you open them:
- **macOS:** right-click the app → Open. Or run `xattr -dr com.apple.quarantine /Applications/Sweep.app`.
- **Windows:** SmartScreen → More info → Run anyway.

To ship publicly, add code signing (an Apple Developer ID plus notarization, and a Windows code-signing certificate). tauri-action supports both through secrets.

## Project layout

```
src/                    React UI
  api.ts                typed wrappers for every backend command
  ui.tsx                shared pieces (progress, confirm modal, folder picker)
  tabs/                 one file per tab
src-tauri/src/
  lib.rs                Tauri commands + app setup
  junk.rs               temp/cache categories per OS
  files.rs              large-file + duplicate scans, guarded trash
  startup.rs            login items (Windows registry / macOS launchd)
  util.rs               walking, progress events, trash, reveal-in-folder
```

## Known limits (v0.1)

- macOS Login Items added through System Settings (the SMAppService ones) can't be listed without private APIs. The Startup tab has a button that opens that settings pane.
- Space freed by trashing only comes back once you empty the Trash / Recycle Bin.
- Safari's cache needs Full Disk Access, so it's left out.
