# BS: Sunburst Launcher

Lightweight, open-source launcher for **BS: Sunburst**, built with **Rust + WebView2**.
No Electron, no bundled browser, no Node.js — the UI renders in the system WebView2
runtime with aggressive memory tuning, so the launcher stays tiny in RAM.

## Features

- **Fluent-style frameless window** with a custom title bar (drag, minimize, maximize, close);
  resize it by any edge or corner; window size and position are remembered between launches
- **Native game picker** — the folder button opens a Windows file dialog that accepts
  only `.exe` files; pick `BS Sunburst.exe` once and the full path is remembered
- **Auto-detect game** — looks for `BS Sunburst.exe` in common folders (next to the launcher,
  Desktop, Downloads, Documents, Program Files, `Games` on local disks) when the path is
  not set or the file is gone
- **One-click Play** — launches the game from its own directory, with a launching spinner
  and clear error toasts (path not set, file missing, launch failure)
- **Close on launch** — optional setting that closes the launcher automatically once the game starts
- **Self-update** — checks GitHub Releases on startup (toggleable), shows release notes
  rendered as **Markdown** in-app, then downloads the new version, verifies its SHA-256
  and restarts; the portable `.exe` updates itself in place
- **English / Russian UI** — follows the Windows language on first launch, switchable in Settings
- **Persistent settings** — stored atomically in `%APPDATA%\SunburstLauncher\settings.json`
- **Single instance** — a named mutex prevents duplicate launchers
- **Installer** — per-user setup (no admin rights) with Start Menu shortcut, optional
  desktop icon, and automatic WebView2 Runtime installation if it is missing
- **Portable build** — a single self-contained `.exe` with the whole UI embedded
- **Signed releases** — both executables are signed with keyless Sigstore (cosign)

## Download

Get the latest build from [Releases](https://github.com/meetreloot/sunburst-launcher/releases/latest):

| File | Description |
| ---- | ----------- |
| `SunburstLauncher-Setup-<version>.exe` | Installer (recommended): optional desktop icon, auto-installs WebView2 if missing |
| `sunburst-launcher.exe` | Portable: run directly, no installation |
| `assets.zip` | All launcher assets (`ui/` and `icons/`); both executables already include them |
| `SHA256SUMS.txt` | SHA-256 checksums |
| `*.exe.bundle` | Sigstore signature bundles (see below) |

### Requirements

- Windows 10/11 x64
- Microsoft Edge WebView2 Runtime (preinstalled on up-to-date systems;
  the setup installs it automatically, or grab it
  [from Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/))

### Verifying signatures

Releases are signed with keyless Sigstore via GitHub Actions OIDC.
With [cosign](https://docs.sigstore.dev/cosign/installation/) installed:

```bash
cosign verify-blob \
  --bundle SunburstLauncher-Setup-0.0.4.exe.bundle \
  --certificate-identity "https://github.com/meetreloot/sunburst-launcher/.github/workflows/release.yml@refs/tags/v0.0.4" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \
  SunburstLauncher-Setup-0.0.4.exe
```

## Usage

1. Run the launcher (installer or portable `.exe`).
2. The game is auto-detected in common folders; if not found, click the **folder
   button** and select `BS Sunburst.exe` (only `.exe` files are accepted).
   The status under the game title turns green: *Path set*. If the file is later moved
   or deleted, it changes to *Game file not found*.
3. Click **Play**. The game starts; the launcher closes if *Close on launch* is enabled.
4. Settings: *Close on launch*, *Auto-update*, *Auto-detect game*, *Language* (EN/RU).
5. The download button checks for updates; when one is available you get the release
   notes in-app and an **Update now** button that installs it and restarts the launcher.

## Building from source

Prerequisites: [Rust (stable, MSVC toolchain)](https://rustup.rs/) on Windows.

```powershell
# Debug build (devtools + context menu enabled)
cargo run

# Optimized release build -> target\release\sunburst-launcher.exe
cargo build --release

# Tests (add `-- --include-ignored` for the ones that need internet)
cargo test
```

The release `.exe` embeds the application icon and version metadata via
[`winresource`](https://crates.io/crates/winresource) (applied automatically on Windows builds).

### Building the installer

With [Inno Setup 6](https://jrsoftware.org/isinfo.php) installed:

```powershell
cargo build --release
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DAppVersion=0.0.4 installer\setup.iss
# -> dist\SunburstLauncher-Setup-0.0.4.exe
```

## CI and releasing

- [`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs on every PR and push to
  `main`: `cargo fmt --check`, `cargo clippy -D warnings`, tests, release build,
  a smoke test that starts and controls the real launcher
  ([`smoke.mjs`](.github/scripts/smoke.mjs)), and an Inno Setup compile check.
- [`.github/workflows/release.yml`](.github/workflows/release.yml) publishes releases:

1. Bump `version` in `Cargo.toml` and `Cargo.lock` (the workflow fails if it does not match
   the tag) and add a `## <version>` section to [`CHANGELOG.md`](CHANGELOG.md).
2. Tag and push:

   ```bash
   git tag v0.0.5
   git push origin v0.0.5
   ```

The release workflow then, on `windows-latest`:

- builds the release `.exe` (`cargo build --release --locked`, icon embedded);
- compiles the Inno Setup installer;
- packs `ui/`, `icons/` and `LICENSE` into `assets.zip`;
- signs both executables with **keyless Sigstore** (`cosign sign-blob`, GitHub OIDC);
- generates a **detailed changelog** from the `CHANGELOG.md` section and the commits since the previous tag —
  grouped into Features / Bug Fixes / Performance / Refactoring / Documentation /
  Build & CI / Other, with commit hashes, authors, release stats and a compare link
  (see [`.github/scripts/changelog.sh`](.github/scripts/changelog.sh));
- computes SHA-256 checksums;
- publishes a GitHub Release with the portable `.exe`, the setup `.exe`, `assets.zip`, checksums
  and signature bundles.

Conventional commit prefixes (`feat:`, `fix:`, `perf:`, `refactor:`, `docs:`, `ci:`, `chore:`)
produce the cleanest changelogs. The workflow can also be re-run manually via
**Actions → Release → Run workflow** for an existing tag.

## Project structure

```
├── src/
│   ├── main.rs        # Window + WebView2 setup, event loop, single instance, geometry
│   ├── ipc.rs         # IPC command dispatch (JSON bridge to the UI)
│   ├── settings.rs    # Persistent settings, atomic writes
│   ├── update.rs      # Self-update: GitHub Releases, SHA-256 verification, install
│   ├── detect.rs      # Game auto-detection in common folders
│   ├── error.rs       # Error codes translated by the UI
│   ├── win.rs         # Win32 helpers (message box, UAC launch)
│   └── assets.rs      # Serves the embedded UI over a custom protocol
├── ui/
│   ├── index.html     # Launcher UI (Fluent-style, vanilla HTML)
│   ├── style.css      # Styling
│   ├── app.js         # UI logic, i18n (EN/RU), promise-based IPC bridge
│   ├── logo.webp      # Game logo (embedded in the binary)
│   └── vendor/        # marked + DOMPurify (offline Markdown rendering, sanitized)
├── icons/icon.ico     # Application / installer / shortcut icon
├── installer/setup.iss            # Inno Setup script (desktop icon task, WebView2 check)
├── .github/workflows/ci.yml       # PR checks: fmt, clippy, build, installer compile
├── .github/workflows/release.yml  # Tag → build → sign → installer → changelog → release
├── .github/scripts/changelog.sh   # Detailed changelog generator
├── .github/scripts/smoke.mjs      # Smoke test for the real .exe (used by CI)
├── CHANGELOG.md       # Release notes for each version
├── AI.md              # Rules for AI assistants working on this repository
├── LICENSE            # MIT
└── build.rs           # Embeds icon + version info into the .exe (Windows only)
```

### IPC commands

The UI calls Rust via `invoke(cmd, payload)` (a ~20-line promise bridge in `app.js`):

| Command | Description |
| ------- | ----------- |
| `app_version` | Launcher version from `Cargo.toml` |
| `get_settings` / `save_settings` | Load / persist settings JSON |
| `pick_game_exe` | Native file dialog, `.exe` filter only (worker thread) |
| `find_game` | Scan common folders for the game exe (worker thread) |
| `game_ready` | Whether the saved path points to an existing file |
| `launch_game` | Validates the saved path and starts the game, with a UAC prompt if needed (worker thread) |
| `check_update` | Latest GitHub release: version + Markdown notes (worker thread) |
| `install_update` | Download the new version, verify SHA-256, install it (worker thread) |
| `open_releases` / `open_url` | Open the releases page / a GitHub link in the browser |
| `window_minimize` / `window_maximize` / `window_close` / `window_drag` / `window_resize` / `window_state` | Native window control |

Add new commands in `src/ipc.rs::dispatch`.

## Memory efficiency

- **No framework runtime**: `tao` + `wry` talk to WebView2 directly — no Electron/Node/Tauri layer.
- **Single renderer process** (`--renderer-process-limit=1`, `--process-per-site`) and a 96 MB JS heap cap.
- Background networking, sync, component updates, autofill, autoplay and zoom hotkeys are disabled.
- The event loop uses `ControlFlow::Wait` — zero CPU usage when idle.
- UI assets are embedded in the binary (`include_str!`/`include_bytes!`) and served over a
  locked-down custom protocol; navigation outside the UI is blocked.
- TLS uses the OS stack (schannel) — no bundled crypto library.
- Release profile: `opt-level="z"`, fat LTO, `codegen-units=1`, `panic="abort"`, stripped symbols.
- DevTools and context menus are enabled only in debug builds.

## License

[MIT](LICENSE)
