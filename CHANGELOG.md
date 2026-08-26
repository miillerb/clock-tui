# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

This file was reconstructed from the git history, which uses
[Conventional Commits](https://www.conventionalcommits.org/). Releases up to and
including `v0.13.2` are the upstream fork's; entries below `v0.6.1` belong to the
original [`race604/clock-tui`](https://github.com/race604/clock-tui) and are
summarised rather than enumerated.

## [Unreleased]

### Added

- **Theme registry in `theme.toml`.** Themes can be registered outside the
  binary's built-in set, found through the same XDG search as `config.toml`. A
  registered theme overrides a built-in of the same name, so the file extends
  and substitutes with one mechanism. A role left unset inherits the base
  style; a bad color drops only its own theme and reports which theme and role.
- `--list-themes`, printing built-in plus registered names. Without it a typo
  in `theme.toml` is indistinguishable from a theme that renders like the
  default.
- `parse_color` accepts 256-palette indices (`colour171`, `color171`, `171`),
  for `--color` as well as for theme roles. Previously only names and hex were
  accepted, and the sixteen names are remapped by the client terminal's scheme,
  so an absolute palette index was unreachable.
- `flexoki` theme for both widget scripts, using the [Flexoki](https://stephango.com/flexoki)
  400 series in truecolor (`38;2;R;G;B`) rather than 256-palette approximations,
  since the palette is defined in hex.
- `tclock-gh-pending` widget: open pull requests and issues across the
  authenticated user's repositories, grouped by repository, with bot-authored
  entries marked and a `--details` mode for a popup action. Ships with inline
  unit tests behind `--self-test`.
- `deny.toml` for `cargo-deny`: license allow-list, banned wildcard
  dependencies, and a crates.io-only source policy.
- `CHANGELOG.md` (this file).

### Changed

- **Clock header is now rendered in pt-BR** — `Quarta-feira, 26 de agosto de 2026`
  instead of `Wednesday, August 26 2026`. Implemented with fixed weekday and
  month tables rather than chrono's `unstable-locales` feature, to avoid
  widening the dependency surface for two words.
- **The timezone moved to its own header line.** A long IANA name such as
  `America/Sao_Paulo` pushed the date off-center on narrow terminals.
- CI reordered into three dependent jobs — Lint, then Security, then Tests —
  replacing the single `build` job. A supply-chain finding now stops the
  pipeline before the test job runs.
- CI Security stage runs `cargo audit --deny warnings` and `cargo deny check`.
  The `--deny warnings` flag is deliberate: `cargo-audit` exits 0 on
  informational advisories by default.
- CI Tests stage runs `shellcheck --severity=warning` and the widget scripts'
  own `--self-test`.
- `xtask` declares `license = "MIT"` and pins its path dependency, both required
  for `cargo deny check` to pass.

### Fixed

- **Header text is centered by character count, not byte length.** `text.len()`
  is bytes, so an accented header such as `Sábado, 1 de março de 2026` was
  shifted left of center by exactly its accent count. Latent upstream; only
  observable once the header carried accents.
- **A multi-line header no longer disappears.** Vertical padding grows by two
  rows per extra header line, not one: `render_centered` splits a block's
  padding evenly above and below the clock, so a single added row was rounded
  away by integer division and the clearance check then refused to draw the
  header at all.

### Security

- `lru` updated from 0.18.0 to 0.18.2, resolving
  [RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253) —
  potential use-after-free from missing panic safety in `LruCache::pop()`,
  reachable transitively through `ratatui-core`.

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

[Unreleased]: https://github.com/akitaonrails/clock-tui/compare/v0.13.2...HEAD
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
