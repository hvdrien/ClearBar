# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-09

### Added
- A small window, shown when `clearbar.exe` is opened: on or off, memory used, apply again, start with Windows, uninstall. It is a standard Windows dialog, in English or in French, and it closes completely.
- A Start menu shortcut, so that ClearBar can be found with Windows search. It is created when ClearBar is turned on or set to start with Windows, and removed by *Uninstall*.

### Fixed
- ClearBar did not always start with Windows: Explorer could skip its `Run` registry entry. It now starts through a per-user Task Scheduler task run at sign-in, and moves an existing 0.1.0 entry to it.
- Right after sign-in, ClearBar now waits up to two minutes for the taskbar to appear.

### Changed
- Running `clearbar` without options opens the window; the background part is `clearbar --background`.

## [0.1.0] - 2026-12-08

First version.

- Makes the taskbar background invisible, and gives it back on `--quit`.
- Applies it again when Explorer restarts, or when the screens or the Windows colours change.
- Leaves Explorer alone if it restarts three times within a minute.
- `--install` and `--uninstall`: start with Windows, or not.
- Application icon, version information and manifest embedded in the executable.

[Unreleased]: ../../compare/v0.2.0...HEAD
[0.2.0]: ../../compare/v0.1.0...v0.2.0
[0.1.0]: ../../releases/tag/v0.1.0
