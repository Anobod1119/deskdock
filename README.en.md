<div align="center">

# DeskDock

**A macOS-style desktop experience for Windows 11, built natively with Rust + GPUI — Dynamic Island, Launchpad, Stage Manager and glass effects.**

No WebView. No Electron. No frontend toolchain. One native Windows process.

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.101%2B-orange.svg)](rust-toolchain.toml)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4.svg)](#requirements)
[![CI](https://github.com/Anobod1119/deskdock/actions/workflows/ci.yml/badge.svg)](https://github.com/Anobod1119/deskdock/actions/workflows/ci.yml)

[简体中文](README.md) · [Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

</div>

![DeskDock preview](docs/assets/preview.png)

## What is DeskDock?

DeskDock recreates a few of the most recognisable macOS desktop interactions on Windows 11 using [GPUI](https://gpui.rs) (Zed's GPU UI framework, rendering through Direct3D 11 / Direct2D / DirectWrite into DirectComposition):

| Module | What it does |
| --- | --- |
| **Dynamic Island** | A black capsule pinned to the top-center of the screen. Idle it shows the clock, a live dot, the current media title with animated equaliser bars, the Stage Manager state and battery. Hovering for ~170 ms expands it into a glass dashboard. |
| **Launchpad** | A full-screen acrylic overlay that scans every Start Menu shortcut, shows a searchable 7-column grid with real high-resolution shell icons, and launches apps with a click or Enter. |
| **Stage Manager** | A glass strip on the left edge that groups open windows by app. The current stage gets a large live thumbnail; other apps sit below as cards. Click to switch, hit `×` to close a window. |
| **Glass effects** | The Launchpad uses Windows acrylic blur (`WindowBackgroundAppearance::Blurred`); the island and sidebar are painted with layered translucent gradients, hairline strokes and soft colour washes. |
| **fly-island companion** | Detects, launches and focuses [fly-island](https://github.com/flyl1u/fly-island) and moves the compact DeskDock capsule out of its way while it is running. |

The only runtime dependency is the Rust standard library plus Win32/WinRT bindings from the `windows` crate. Icons are hand-written SVGs inlined at compile time. There are no bundled fonts or frontend assets.

## Highlights

<table>
<tr>
<td align="center"><img src="docs/assets/island.png" width="420" alt="Dynamic Island expanded"><br><sub>Dynamic Island — hover to expand into a glass dashboard</sub></td>
<td align="center"><img src="docs/assets/stage.png" width="200" alt="Stage Manager"><br><sub>Stage Manager — live thumbnails grouped by app</sub></td>
</tr>
</table>

<p align="center"><img src="docs/assets/launchpad.png" width="820" alt="Launchpad"><br><sub>Launchpad — search, arrow keys, Enter to launch, Esc to close</sub></p>

- **Now playing from Windows SMTC** (System Media Transport Controls): whatever registers a media session (Spotify, browsers, NetEase Cloud Music, QQ Music, Bilibili, Douyin, …) shows up on the island with working play/pause, previous and next controls.
- **Pin & collapse**: pin the expanded panel so it stays open, or collapse it with one click.
- **Search matches display names and executable names**, case-insensitively (`wechat` finds 微信). Up/Down jump a full row at a time.
- **Stage thumbnails** are captured on a worker thread with `PrintWindow`, cropped to the visible DWM frame, downscaled to at most `336×210` and dropped as soon as the window closes. Near-blank captures (some terminals, protected or full-screen surfaces) gracefully fall back to a gradient placeholder card.
- **Docking without overlap**: while fly-island runs, the compact capsule docks beside its stage window; with the Stage Manager strip visible it prefers the right side, otherwise the left, and returns to top-center when fly-island exits.

## Memory

> Goal: **DeskDock's working set stays under 40 MB** (release build, idle).

**Environment**: AMD Ryzen 9 7945HX · 24 GB RAM · NVIDIA GeForce RTX 4060 Laptop GPU, Windows 11 Pro 26H2 (Build 26300), single 1920×1080 display @ 100%.

**Method** — launch the release binary (`cargo build --release`, a single 8.7 MB exe), let it settle for 6 seconds, then sample with the bundled script. It reads the same **private working set** that Task Manager shows in its "Memory" column (`\Process(deskdock)\Working Set - Private`) and also reports total working set and commit size:

```powershell
./scripts/measure-memory.ps1 -Samples 8 -IntervalSeconds 2
```

| Scenario | Task Manager "Memory"<br>(private working set) | Total working set<br>(incl. shareable pages) | Commit | Samples |
| --- | --- | --- | --- | --- |
| Idle after launch (Launchpad never opened) | avg **27.2 MB** / max **27.2 MB** | avg 83.9 MB / max 83.9 MB | peak 93.8 MB | 8 × 2 s |
| Dynamic Island expanded (hover) | avg **35.7 MB** / max **36.8 MB** | avg 93.9 MB / max 95.0 MB | peak 115.3 MB | 3 × 2 s |
| Launchpad open (183 apps) | avg **36.1 MB** / max **37.1 MB** | avg 94.1 MB / max 95.2 MB | peak 127.2 MB | 4 × 2 s |

Peak total working set was 107.2 MB. **By Task Manager's definition, all three scenarios stay under 40 MB.**

How to read the two numbers:

- **Task Manager "Memory" = private working set** — physical pages owned exclusively by the process. 27.2 MB idle, 35.7 MB with the island expanded, 36.1–37.1 MB with Launchpad open.
- **Total working set of 84–95 MB** also includes shareable pages: the D3D11 / DirectComposition pipeline, the NVIDIA user-mode driver, DirectWrite font caches, system DLLs. Those pages are shared between processes and are not counted in Task Manager's per-process memory.
- For reference, a blank GPUI 0.3.0 window in a release build uses about **16 MB private / 55 MB total working set** on this machine. DeskDock's three overlay windows, 183 apps and icons, Stage Manager previews and media polling add roughly **11 MB of private memory** on top of that baseline.
- The "MB 内存" tile in the expanded island reads the same `WorkingSetPrivateSize` value once per second through `NtQuerySystemInformation(SystemProcessInformation)` (34.5 MB in the screenshot).
- An earlier build used the system JUMBO image list, which caches every icon at 256×256 inside our process (~256 KB × 183 ≈ 42 MB). Switching to `PrivateExtractIconsW` with 56 px icons cut idle total working set from about 119 MB to about 84 MB (27.2 MB private working set). The in-app readout first used a PDH counter, but the PDH runtime cost ~8 MB extra, so it now uses a single system call instead.
- If your measurements are noticeably higher (many browser tabs, multiple 4K screens, another GPU driver), please open an issue with your environment — we keep optimising.

## Requirements

- Windows 11 x64 (Windows 10 1809+ may work but is untested)
- To build: Rust **1.101.0+** (pinned in `rust-toolchain.toml`) and Visual Studio Build Tools with the *Desktop development with C++* workload
- No WebView2, .NET or VC++ redistributable is required at runtime (CRT is statically linked)

## Quick start

Download `DeskDock-windows-x64.zip` from [GitHub Releases](https://github.com/Anobod1119/deskdock/releases) (or the [Gitee mirror](https://gitee.com/wzh1119/deskdock/releases)), extract it and double-click `DeskDock.exe`. There is no main window: the island appears at the top and Stage Manager on the left.

Build from source:

```powershell
git clone https://github.com/Anobod1119/deskdock.git
cd deskdock
cargo run --release
```

The first build compiles GPUI and the D3D11 renderer, which takes a few minutes.

## Shortcuts & controls

| Shortcut / action | Effect |
| --- | --- |
| `Ctrl + Alt + Space` | Toggle Launchpad (global hotkey) |
| `Ctrl + Alt + S` | Toggle the Stage Manager sidebar |
| `Ctrl + Alt + I` | Hide / show the Dynamic Island (the process keeps running) |
| Hover the capsule | Expand after ~170 ms; collapse ~420 ms after leaving (unless pinned) |
| Pin / collapse buttons | Pin the expanded panel / collapse immediately |
| Launchpad `↑ ↓ ← →` | Move selection (up/down jump 7 apps, one row) |
| Launchpad `Enter` / click | Launch the selected app and close Launchpad |
| Launchpad `Esc` | Close Launchpad |
| Stage Manager click / `×` | Focus (restore) that window / send `WM_CLOSE` |

## fly-island integration

[fly-island](https://github.com/flyl1u/fly-island) is a full-featured Tauri 2 + React Dynamic Island for Windows. DeskDock integrates with it as a **companion** instead of embedding its window:

1. **Discovery** — enumerates visible `fly-island.exe` windows, picks the wide stage window pinned to the top edge, and probes common install paths (`%LOCALAPPDATA%\fly-island\fly-island.exe`, `%ProgramFiles%\fly-island\fly-island.exe`, …). Override with the `DESKDOCK_FLY_ISLAND` environment variable.
2. **Card button** — not installed → *Download* opens its Releases page; installed but not running → *Launch*; running → *Focus* brings its main window forward.
3. **Automatic avoidance** — while fly-island runs (and when it overlaps the centred capsule slot), the compact capsule docks to the left of its stage window when the sidebar is hidden, or to the right when the sidebar occupies the left edge. When fly-island exits, the capsule returns to top-center.
4. **Why not host it with `SetParent`?** fly-island is a separate WebView2 app, not a linkable Rust library. It repositions and resizes its own window at runtime to fit its island layout, so reparenting it would fight its geometry, focus and click-through logic. Its multi-process WebView2 runtime would also blow past the 40 MB budget. Keeping both apps native and coordinating only placement and entry points is the robust integration.

## How the glass is made

- **Launchpad**: the window requests `WindowBackgroundAppearance::Blurred`; GPUI's Windows backend enables `ACCENT_ENABLE_ACRYLICBLURBEHIND` via `SetWindowCompositionAttribute`, and GPUI's per-pixel transparent DirectComposition surface layers a dark translucent gradient on top of the blurred desktop.
- **Island / sidebar**: `WindowBackgroundAppearance::Transparent` plus custom glass — near-black gradients, `rgba(255,255,255,0.10–0.24)` strokes and fills, soft blue/purple/pink colour washes and 22–30 px rounded corners clipped by the window.
- Every overlay uses `WindowKind::PopUp` (`WS_EX_TOOLWINDOW | WS_EX_TOPMOST`), so it stays out of the taskbar and Alt+Tab and floats above normal windows.

See [docs/architecture.md](docs/architecture.md) for the event flow, threading model and Win32 details.

## Project layout

```text
src/
  main.rs       entry point: channels, worker threads, three windows
  state.rs      AppState + BgEvent handling + unit tests
  island.rs     Dynamic Island view (animation, dashboard, media controls)
  launchpad.rs  Launchpad view
  stage.rs      Stage Manager view
  media.rs      Windows SMTC worker thread
  win.rs        all unsafe Win32 helpers (window poser thread, hotkeys, icons, previews)
  theme.rs      design tokens
  icons.rs      inline SVG icons
assets/icons/   14 hand-written SVG icons
docs/           architecture notes and README images
scripts/        measure-memory.ps1, push-all.ps1
.github/        CI, release, Gitee mirror workflows, issue/PR templates
```

## Development

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

- Set `RUST_LOG=debug` for verbose logs (window enumeration, fly-island discovery, media sessions). Release builds use the Windows GUI subsystem, so there is no console window.
- CI runs fmt, clippy, unit tests and a release build on `windows-latest`, and uploads the binary artifact, and publishes a GitHub Release when a `v*` tag is pushed.

## Roadmap

- [ ] Settings panel: custom hotkeys, module toggles, glass intensity, run at login, tray icon
- [ ] IME composition and pinyin-initial search in Launchpad
- [ ] Multi-monitor support
- [ ] Optional Stage Manager "focus mode" that minimises other apps when switching stages
- [ ] More live activities (downloads, timers, weather) and dual-source auto-update

## Open source & maintenance

| Item | Location |
| --- | --- |
| License | [LICENSE](LICENSE) (MIT) |
| Contributing guide | [CONTRIBUTING.md](CONTRIBUTING.md) (written in Chinese, English contributions welcome) |
| Code of Conduct | [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| Security policy | [SECURITY.md](SECURITY.md) |
| Changelog | [CHANGELOG.md](CHANGELOG.md) |
| CI / Release / Gitee mirror | `.github/workflows/` |
| Issue & PR templates | `.github/ISSUE_TEMPLATE/`, `.github/pull_request_template.md` |

**Dual-repository workflow** (GitHub is the canonical repo, Gitee is a read-only mirror):

1. Create an empty public repository named `deskdock` on both GitHub and Gitee.
2. Add both remotes and push once:

   ```powershell
   git remote add origin https://github.com/<you>/deskdock.git
   git remote add gitee  https://gitee.com/<you>/deskdock.git
   ./scripts/push-all.ps1
   ```

3. Add repository secrets `GITEE_REPO` (`<you>/deskdock`) and `GITEE_TOKEN` (Gitee personal token with the `projects` scope) on GitHub. The `Mirror to Gitee` workflow then keeps `main` and tags in sync; without the secrets it skips silently.
4. Releases: bump `Cargo.toml` + `CHANGELOG.md`, commit, then `git tag -a vX.Y.Z -m "DeskDock vX.Y.Z"` and `git push origin main --follow-tags`. Attach the same zip and changelog to the Gitee release page.

> Repositories: GitHub (canonical) <https://github.com/Anobod1119/deskdock> · Gitee mirror <https://gitee.com/wzh1119/deskdock>.

## Known limitations

- Windows 11 x64 only; all overlays and icon placement target the primary monitor (no multi-monitor support yet).
- To keep Latin/pinyin search reliable, Launchpad detaches the IME while open, so Chinese characters cannot be composed directly in the search box; search Chinese-named apps by their English or executable name (e.g. `wechat` → 微信).
- Stage Manager groups, previews and switches windows but does not truly hide other apps' windows the way macOS does. Windows Terminal, exclusive full-screen games and protected windows may show a placeholder card instead of a live preview.
- The fly-island integration is window-level (discovery, focus, launch, placement), not an embedding of its functionality.
- Memory numbers were measured on a single 1080p display; GPU drivers, DPI, wallpapers and window count may shift them by a few MB.

## Acknowledgements & license

- [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) by Zed Industries (Apache-2.0) — the GPU UI framework and its Windows backend.
- [fly-island](https://github.com/flyl1u/fly-island) by flyl1u (GPL-3.0) — inspiration and companion app. DeskDock contains none of its code and only interoperates with it at runtime via window enumeration and executable discovery.
- Icons are hand-written SVGs in a Lucide-like line style.

DeskDock is released under the [MIT License](LICENSE).
