# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Entries are added when a version is tagged, not as each change lands. Work
sitting on a branch between releases is described by its commits and by the
release's compare link; it enters this file at tag time, under that version.

This file was reconstructed from the git history, which uses
[Conventional Commits](https://www.conventionalcommits.org/). Releases up to and
including `v0.13.2` are the upstream fork's; entries below `v0.6.1` belong to the
original [`race604/clock-tui`](https://github.com/race604/clock-tui) and are
summarised rather than enumerated.

## [0.17.0] - 2026-08-28

### Added

- A modal keyboard-shortcuts panel opened with `?`, with keyboard and mouse
  scrolling and Portuguese labels.

## [0.16.1] - 2026-08-27

### Changed

- AI usage gives Kimi the same compact three-line presentation as the other
  providers.
- System health sizes its output to the width reported by tclock.
- Clock widgets keep a consistent two-column gap.

### Fixed

- Widget command errors identify both the command and its source file.
- Seconds are dropped instead of clipped when the clock is too narrow.

### Internal

- Clock widget responsibilities were split into focused modules and covered by
  more targeted tests.

## [0.16.0] - 2026-08-27

### Added

- Widget commands receive the width of their column so they can choose a
  suitable compact layout.

## [0.15.1] - 2026-08-27

### Changed

- The AI usage widget uses a compact panel suited to the clock layout.

## [0.15.0] - 2026-08-27

### Added

- The theme selected with `Shift+T` is persisted outside `config.toml` and
  restored on the next run.

## [0.14.2] - 2026-08-26

### Added

- An AI usage example widget with support for multiple providers.

### Build

- Release archives include generated shell completions and the manpage.

## [0.14.1] - 2026-08-26

### Added

- Registered themes participate in the `Shift+T` cycle.

### Fixed

- Theme names use Unicode-aware normalization.
- Generated CLI assets are tracked and checked for drift in CI.

### Documentation

- Added the custom-theme registry guide.

## [0.14.0] - 2026-08-26

### Added

- Themes can be registered in `theme.toml`, including custom colors and
  overrides for built-in names.

## [0.13.3] - 2026-08-26

### Added

- The Flexoki theme and a GitHub pending-pull-request example widget.

### Changed

- The clock header is rendered in Portuguese with the timezone on its own
  line.
- CI is split into ordered lint, security, and test jobs.

### Security

- `lru` updated to 0.18.2.

## [0.13.2] - 2026-08-25

### Fixed

- Clarified system health diagnostics.

### Security

- `lru` updated to 0.18.2.

## [0.13.1] - 2026-08-05

### Fixed

- Widget process groups terminate portably across `kill` implementations.

## [0.13.0] - 2026-08-05

### Added

- Widget popup actions bound to single characters, and a clock-only layout
  toggled with `z`.

## [0.12.1] - 2026-07-20

### Added

- Config is honoured at `~/.config` and `$XDG_CONFIG_HOME` on all platforms.

### Fixed

- Config path candidates are validated before use.

## [0.12.0] - 2026-07-17

### Added

- Widget groups, cycled with `g`.

### Fixed

- Stale widget group refresh.

## [0.11.4] - 2026-07-11

### Changed

- `evangelion` included in the default theme cycle.

## [0.11.3] - 2026-07-11

### Changed

- `nerv` clock rendered in red.

## [0.11.2] - 2026-07-11

### Added

- `evangelion` and `nerv` split into separate themes.

## [0.11.1] - 2026-07-11

### Added

- Initial clock theme option (`--theme`).

## [0.11.0] - 2026-07-11

### Added

- Clock-mode chrome is themed.

## [0.10.1] - 2026-07-11

### Fixed

- No process-group cleanup after a widget command succeeds.

## [0.10.0] - 2026-07-11

### Added

- Runtime widget theme cycling (`Shift+T`).

### Fixed

- Btrfs stats read from an accessible mount.

## [0.9.0] - 2026-07-10

### Added

- Bundled `tclock-system-health` widget.

## [0.8.1] - 2026-07-10

### Added

- Titleless clock widgets (`title = ""`).

## [0.8.0] - 2026-07-10

### Added

- Bottom clock widgets (`position = "bottom"`).

## [0.7.0] - 2026-06-29

### Added

- Scrollable clock widgets.

## [0.6.8] - 2026-06-07

### Fixed

- Clock date header formatting.

## [0.6.7] - 2026-06-07

### Changed

- Hardened Rust code and CI.
- README updated to describe the maintained fork.

## [0.6.6] - 2026-06-07

### Fixed

- Breathing room added around the clock datetime.

## [0.6.5] - 2026-06-07

### Fixed

- Clock widget layout adjusted.

## [0.6.4] - 2026-06-07

### Changed

- Rust dependencies updated.

## [0.6.3] - 2026-06-07

### Fixed

- Clock widget rendering polished.

## [0.6.2] - 2026-06-07

### Changed

- AUR publishing limited to the binary package.

## [0.6.1] - 2026-06-07

First release of the maintained fork.

### Added

- Clock widgets.
- Release and AUR packaging workflows.

### Changed

- Migrated from `tui` to `ratatui`, with follow-up regression fixes.
- Bumped `clap` and fixed the `xtask` package.

### Earlier

Everything before this point is the original `race604/clock-tui`: the four
modes (clock, timer, stopwatch, countdown), config-file support, and the
stopwatch's exit-time display.

[0.17.0]: https://github.com/akitaonrails/clock-tui/compare/v0.16.1...v0.17.0
[0.16.1]: https://github.com/akitaonrails/clock-tui/compare/v0.16.0...v0.16.1
[0.16.0]: https://github.com/akitaonrails/clock-tui/compare/v0.15.1...v0.16.0
[0.15.1]: https://github.com/akitaonrails/clock-tui/compare/v0.15.0...v0.15.1
[0.15.0]: https://github.com/akitaonrails/clock-tui/compare/v0.14.2...v0.15.0
[0.14.2]: https://github.com/akitaonrails/clock-tui/compare/v0.14.1...v0.14.2
[0.14.1]: https://github.com/akitaonrails/clock-tui/compare/v0.14.0...v0.14.1
[0.14.0]: https://github.com/akitaonrails/clock-tui/compare/v0.13.3...v0.14.0
[0.13.3]: https://github.com/akitaonrails/clock-tui/compare/v0.13.2...v0.13.3
[0.13.2]: https://github.com/akitaonrails/clock-tui/compare/v0.13.1...v0.13.2
[0.13.1]: https://github.com/akitaonrails/clock-tui/compare/v0.13.0...v0.13.1
[0.13.0]: https://github.com/akitaonrails/clock-tui/compare/v0.12.1...v0.13.0
[0.12.1]: https://github.com/akitaonrails/clock-tui/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/akitaonrails/clock-tui/compare/v0.11.4...v0.12.0
[0.11.4]: https://github.com/akitaonrails/clock-tui/compare/v0.11.3...v0.11.4
[0.11.3]: https://github.com/akitaonrails/clock-tui/compare/v0.11.2...v0.11.3
[0.11.2]: https://github.com/akitaonrails/clock-tui/compare/v0.11.1...v0.11.2
[0.11.1]: https://github.com/akitaonrails/clock-tui/compare/v0.11.0...v0.11.1
[0.11.0]: https://github.com/akitaonrails/clock-tui/compare/v0.10.1...v0.11.0
[0.10.1]: https://github.com/akitaonrails/clock-tui/compare/v0.10.0...v0.10.1
[0.10.0]: https://github.com/akitaonrails/clock-tui/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/akitaonrails/clock-tui/compare/v0.8.1...v0.9.0
[0.8.1]: https://github.com/akitaonrails/clock-tui/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/akitaonrails/clock-tui/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/akitaonrails/clock-tui/compare/v0.6.8...v0.7.0
[0.6.8]: https://github.com/akitaonrails/clock-tui/compare/v0.6.7...v0.6.8
[0.6.7]: https://github.com/akitaonrails/clock-tui/compare/v0.6.6...v0.6.7
[0.6.6]: https://github.com/akitaonrails/clock-tui/compare/v0.6.5...v0.6.6
[0.6.5]: https://github.com/akitaonrails/clock-tui/compare/v0.6.4...v0.6.5
[0.6.4]: https://github.com/akitaonrails/clock-tui/compare/v0.6.3...v0.6.4
[0.6.3]: https://github.com/akitaonrails/clock-tui/compare/v0.6.2...v0.6.3
[0.6.2]: https://github.com/akitaonrails/clock-tui/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/akitaonrails/clock-tui/releases/tag/v0.6.1
