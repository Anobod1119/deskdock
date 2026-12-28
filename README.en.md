<div align="center">

# DeskDock

**A macOS-style desktop experience for Windows 11 built with Rust + GPUI — Dynamic Island (embedding fly-island), Launchpad, Stage Manager and glass effects.**

DeskDock no longer draws its own Dynamic Island: it embeds [fly-island](https://github.com/flyl1u/fly-island)'s native window into its own top host panel, and pairs it with native GPUI implementations of Launchpad and Stage Manager.

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.101%2B-orange.svg)](rust-toolchain.toml)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4.svg)](#requirements)
[![CI](https://github.com/Anobod1119/deskdock/actions/workflows/ci.yml/badge.svg)](https://github.com/Anobod1119/deskdock/actions/workflows/ci.yml)

[简体中文](README.md) · [Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

</div>

## What is DeskDock?

| Module | What it does |
| --- | --- |
| **Dynamic Island (embedded fly-island)** | DeskDock no longer renders its own island. A dedicated thread owns a transparent, click-through Win32 host window at the screen origin; fly-island's native window is reparented into it as a `WS_CHILD`, and a guard thread restores the child relationship whenever fly-island (tao) rewrites its window style. Collapsed/expanded states, todos, lyrics, agents, notifications and settings are all fly-island's own UI. |
| **Launchpad** | Full-screen acrylic overlay that scans every Start Menu shortcut, with search, arrow-key navigation and Enter to launch (native GPUI). |
| **Stage Manager** | A glass strip on the left edge that groups open windows by app, shows a live thumbnail for the current stage, switches windows on click and sends `WM_CLOSE` from the `×` button (native GPUI). |
| **Glass effects** | Windows acrylic blur on Launchpad (`WindowBackgroundAppearance::Blurred`), layered translucent gradients and strokes on the sidebar; the island's liquid-glass material is drawn by fly-island itself. |

## Preview

### Launchpad

<p align="center"><img src="docs/assets/launchpad.png" width="860" alt="Launchpad"></p>

- Scans the Start Menu program trees, resolves `.lnk` shortcuts and deduplicates by name (183 apps on the test machine).
- Extracts 56 px icons directly from each shortcut's icon location with `PrivateExtractIconsW`, avoiding the system JUMBO image list (which caches every icon at 256×256 inside our process — about 42 MB for 183 apps).
- Search matches display names and target executable names case-insensitively (`wechat` finds 微信). `↑ ↓ ← →` move, `Enter` launches, `Esc` closes.

### Stage Manager

<p align="center"><img src="docs/assets/stage.png" width="300" alt="Stage Manager"></p>

- A worker thread snapshots visible top-level windows every 1.5 s (filtering cloaked UWP apps, tool windows, shell surfaces and DeskDock itself) and captures `PrintWindow` thumbnails scaled to at most `336×210`.
- The foreground app's group is shown as the current stage; click a card to restore/focus that window, use `×` to close it. Blank captures or minimised windows fall back to gradient placeholder cards.

### Dynamic Island (embedded fly-island)

The self-drawn island has been removed. The island on top of the screen is the embedded fly-island window itself; DeskDock discovers/starts fly-island (cleaning up window-less stale instances first), keeps it hosted inside the transparent host panel, lets `Ctrl+Alt+I` hide/show the whole host, and detaches it cleanly on exit so fly-island keeps running on its own.

> New UI and motion polish will follow design reference images and replace the island screenshots afterwards.

## Memory

> Goal: **DeskDock working set under 40 MB** (release build, Task Manager "Memory" column).

**Environment**: AMD Ryzen 9 7945HX · 24 GB RAM · NVIDIA GeForce RTX 4060 Laptop GPU, Windows 11 Pro 26H2 (Build 26300), single 1920×1080 display @ 100%.

| Scenario | Task Manager "Memory"<br>(private working set) | Total working set<br>(incl. shareable pages) | Commit | Samples |
| --- | --- | --- | --- | --- |
| Idle after launch (fly-island hosted, Launchpad never opened) | avg **26.8 MB** / max **26.9 MB** | avg 79.8 MB / max 79.9 MB | peak 92.5 MB | 6 × 2 s |
| Launchpad open (183 apps) | avg **35.2 MB** / max **37.7 MB** | avg 88.9 MB / max 91.4 MB | peak 126.0 MB | 4 × 2 s |
| After closing Launchpad | avg **37.2 MB** (one 43.8 MB transient) | avg 90.8 MB | peak 116.1 MB | 3 × 2 s |

**By Task Manager's definition, idle and Launchpad-open both stay under 40 MB.**

- Only **`deskdock.exe` itself** is counted. fly-island and its WebView2 processes are separate processes (~100 MB range) and are not part of this figure.
- Total working set of 80–91 MB includes shareable D3D11 / DirectComposition / GPU-driver / DirectWrite pages, which are not counted in Task Manager's per-process memory.
- Reference: a blank GPUI 0.3.0 window in a release build uses about **16 MB private / 55 MB total working set** here; DeskDock's Launchpad, Stage Manager, 183 app icons and thumbnail capture add roughly **11 MB of private memory**. The island host is a plain Win32 window without an extra swapchain.
- The early JUMBO icon list (~42 MB) and a PDH counter (~8 MB) have been removed; the self-drawn island and SMTC media polling thread were deleted with this redesign.

Reproduce with `./scripts/measure-memory.ps1 -Samples 8 -IntervalSeconds 2`.

## Requirements & quick start

- Windows 11 x64
- **fly-island** (recommended): install from [fly-island Releases](https://github.com/flyl1u/fly-island/releases/latest) so DeskDock can embed it as the island; without it, Launchpad and Stage Manager still work.
- Building: Rust **1.101.0+** and Visual Studio Build Tools (*Desktop development with C++*).

Download `DeskDock-windows-x64.zip` from [GitHub Releases](https://github.com/Anobod1119/deskdock/releases) (or the [Gitee mirror](https://gitee.com/wzh1119/deskdock/releases)), extract and run `DeskDock.exe`. To build from source:

```powershell
git clone https://github.com/Anobod1119/deskdock.git
cd deskdock
cargo run --release
```

## Shortcuts

| Shortcut / action | Effect |
| --- | --- |
| `Ctrl + Alt + Space` | Toggle Launchpad |
| `Ctrl + Alt + S` | Toggle the Stage Manager sidebar |
| `Ctrl + Alt + I` | Hide / show the island host (and the embedded fly-island) |
| Launchpad `↑ ↓ ← →` | Move selection (up/down jump one row of 7) |
| Launchpad `Enter` / click | Launch the selected app and close Launchpad |
| Launchpad `Esc` | Close Launchpad |
| Stage Manager click / `×` | Focus (restore) that window / send `WM_CLOSE` |
| Dynamic Island | Interaction (click/hover trigger, panels) is entirely fly-island's own |

**Graceful exit**: send `WM_CLOSE` to the `DeskDockIslandHost` window; DeskDock detaches fly-island (restoring it as a normal top-level window) before quitting, so fly-island keeps running. **Do not force-kill DeskDock** (`Stop-Process -Force` / `taskkill /F`): the hosted fly-island window is destroyed with its parent; DeskDock cleans up the stale fly-island instance and restarts it on the next launch.

## How the fly-island embedding works

1. **Transparent host window** — the `deskdock-host` thread creates a plain Win32 window at `(0, 0)` sized `screen width × (screen height − 100)`, made transparent with `DwmEnableBlurBehindWindow`; `WM_NCHITTEST` lets clicks pass through wherever the island is not present.
2. **No moving needed** — the host client origin equals the screen origin, so after `SetParent(fly, host)` fly-island's self-computed stage coordinates such as `(410, 0)` remain valid. Its geometry, resize and expand logic work unmodified.
3. **Guard thread** — tao rewrites `GWL_STYLE` back to top-level styles whenever fly-island toggles cursor passthrough or focus, which can kick the child out of our host. `deskdock-host-guard` checks every 4 ms and immediately re-parents/restores `WS_CHILD`.
4. **Mouse routing** — clicks are delegated to the child hierarchy only when the cursor is inside the child rect and fly-island has not set `WS_EX_TRANSPARENT` (i.e. the cursor is over the island shape); everywhere else the host returns `HTTRANSPARENT`.
5. **Avoiding game detection** — the host stays activatable (so WebView2 receives clicks/focus) but stops 100 px above the monitor bottom: a foreground window covering the whole monitor would be treated as a fullscreen game by fly-island and retract the island.
6. **Startup & recovery** — if fly-island is installed but not running, DeskDock kills any stale window-less instance and relaunches it; the 1.5 s Stage Manager poll discovers the window and embeds it.
7. **Why not a GPUI window as host?** GPUI's Windows backend uses `WS_EX_NOREDIRECTIONBITMAP` + DirectComposition, which hides child HWNDs behind its swapchain (verified). The host is therefore a plain Win32 window on its own thread.

See [docs/architecture.md](docs/architecture.md) for details.

## Project layout

```text
src/
  main.rs       entry point: channels, worker threads, Launchpad + Stage Manager windows, quit hooks
  host.rs       plain Win32 island host thread + guard thread + fly-island embed/detach
  state.rs      AppState, BgEvent handling and unit tests
  launchpad.rs  Launchpad view
  stage.rs      Stage Manager view
  win.rs        all unsafe Win32 helpers (hotkeys, poser thread, icons, previews, fly-island discovery)
  theme.rs      design tokens
  icons.rs      inline SVG icons
assets/icons/   4 hand-written SVG icons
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

- Set `RUST_LOG=debug` for verbose logs (window enumeration, fly-island embedding/host guard, Launchpad and Stage Manager). Release builds use the GUI subsystem.
- 5 unit tests cover app search/filtering, friendly app names, thumbnail sizing and UTF-16 conversion.
- CI runs fmt, clippy, tests and a release build on `windows-latest`; pushing `v*` tags publishes a GitHub Release; `main`/tag updates are mirrored to Gitee through the `Mirror to Gitee` workflow.

## Roadmap

- [ ] Redesign host panel UI & motion from design reference images (glass frame, shadow, transitions tied to fly-island's expanded size)
- [ ] Tray icon / menu: show/hide modules, graceful quit, launch at login
- [ ] Settings panel: custom hotkeys, module toggles
- [ ] IME composition and pinyin-initial search in Launchpad
- [ ] Multi-monitor support
- [ ] Optional Stage Manager focus mode

## Open source & maintenance

| Item | Location |
| --- | --- |
| License | [LICENSE](LICENSE) (MIT) |
| Contributing guide | [CONTRIBUTING.md](CONTRIBUTING.md) |
| Code of Conduct | [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| Security policy | [SECURITY.md](SECURITY.md) |
| Changelog | [CHANGELOG.md](CHANGELOG.md) |
| CI / Release / Gitee mirror | `.github/workflows/` |
| Issue & PR templates | `.github/ISSUE_TEMPLATE/`, `.github/pull_request_template.md` |

Repositories: GitHub (canonical) <https://github.com/Anobod1119/deskdock> · Gitee mirror <https://gitee.com/wzh1119/deskdock>. Gitee mirroring is automatic via the `GITEE_REPO` / `GITEE_TOKEN` repository secrets; `scripts/push-all.ps1` pushes both remotes locally.

## Known limitations

- Windows 11 x64, primary monitor only (no multi-monitor Launchpad/sidebar yet).
- The island requires fly-island to be installed; without it there is no top island (Launchpad and Stage Manager still work).
- Embedding uses a guard thread against tao's style rewrites; for a few milliseconds during cursor enter/leave the child relationship may be corrected. Normal click-to-expand, collapse and input work.
- Force-killing DeskDock destroys the hosted fly-island window; use graceful `WM_CLOSE` exit. Stale fly-island instances are cleaned up on the next start.
- The host window is `screen height − 100` tall; fly-island panels taller than that would be clipped at the bottom.
- Launchpad detaches the IME while open, so Chinese characters cannot be composed directly in its search box; search by English or executable name instead.
- Stage Manager groups, previews and switches windows but does not truly hide other apps' windows; terminals or protected surfaces may show placeholder cards.
- Memory numbers were measured on a single 1080p display; GPU drivers, DPI and window count may shift them by a few MB.

## Acknowledgements & license

- [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) by Zed Industries (Apache-2.0).
- [fly-island](https://github.com/flyl1u/fly-island) by flyl1u (GPL-3.0) — the island itself; DeskDock contains none of its code and only hosts its window at runtime as a separate process.

DeskDock is released under the [MIT License](LICENSE).
