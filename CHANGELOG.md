# Changelog

All notable changes to DeskDock are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-12-28

### Changed

- **The Dynamic Island is now fly-island itself.** DeskDock no longer draws its own
  island; a dedicated Win32 host thread creates a transparent, click-through host
  window at the screen origin and embeds fly-island's native window as a `WS_CHILD`.
  Because the host client origin equals the screen origin, fly-island's own stage
  coordinates stay valid; a guard thread re-asserts the child style/parent whenever
  tao rewrites the window style during cursor-passthrough or focus transitions.
- Host window is activatable but stops 100 px above the monitor bottom so fly-island's
  fullscreen/game detector does not retract the expanded island.
- Startup now auto-launches fly-island when installed but not running (cleaning up
  stale window-less instances first); `Ctrl+Alt+I` hides/shows the host window.
- Graceful quit (`WM_CLOSE` to `DeskDockIslandHost`) detaches fly-island before the
  host is destroyed, so fly-island keeps running independently.

### Removed

- Native GPUI Dynamic Island view (`island.rs`), its dashboard/quick tiles/media card,
  and the SMTC media polling thread (`media.rs`).
- Unused inline SVG icons (now 4: search, sidebar, close, window).

### Measured memory (release, Task Manager "Memory" column / private working set)

- Idle (fly-island hosted): 26.8 MB avg / 26.9 MB max (total working set 79.8 MB).
- Launchpad open (183 apps): 35.2 MB avg / 37.7 MB max (total working set 88.9–91.4 MB).
- After closing Launchpad: 37.2 MB avg (one 43.8 MB transient).

## [0.1.0] - 2026-12-28

### Added

- Dynamic Island: a top-center capsule that expands on hover into a glass dashboard with
  clock, quick actions, now-playing (Windows SMTC), battery, window count and live
  process memory readout.
- Launchpad: full-screen glass overlay with a searchable grid of every app in the
  Windows Start Menu, keyboard navigation and high-resolution shell icons.
- Stage Manager: left-edge glass sidebar that groups open windows by app and switches
  stages with a single click; live window thumbnails captured on a worker thread.
- Global hotkeys: `Ctrl+Alt+Space` (Launchpad), `Ctrl+Alt+S` (Stage Manager),
  `Ctrl+Alt+I` (hide / show the island).
- fly-island companion handoff: auto-detect, launch and focus `fly-island.exe`, and dock
  the compact capsule beside it so the two islands never overlap.

[Unreleased]: https://github.com/Anobod1119/deskdock/compare/v0.2.0...main
[0.2.0]: https://github.com/Anobod1119/deskdock/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Anobod1119/deskdock/releases/tag/v0.1.0
