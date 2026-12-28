# Changelog

All notable changes to DeskDock are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

[Unreleased]: https://github.com/Anobod1119/deskdock/commits/main
