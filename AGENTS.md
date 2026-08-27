# AGENTS.md

## Commands
- CI is three dependent jobs in `.github/workflows/rust.yml`, in this order. Run all before claiming CI parity.
  - **Lint**: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`.
  - **Security**: `cargo audit --deny warnings`, `cargo deny --all-features check`. The `--deny warnings` is deliberate — `cargo-audit` exits 0 on informational advisories, which is how an unsound-but-not-yet-CVE finding stays invisible.
  - **Tests**: `cargo build --locked --verbose`, `cargo test --locked --verbose`, `cargo xtask` followed by `git diff --exit-code assets/gen`, then `shellcheck --severity=warning` and `--self-test` on the widget scripts in `examples/widgets/`.
- The ordering is the point: a supply-chain finding stops the pipeline before the test job spends minutes proving that compromised code behaves.
- Local aliases live in `.cargo/config.toml`: `cargo main -- <tclock args>` runs the app crate, and `cargo xtask` runs the generator helper.
- For package-scoped checks, use the workspace package names: `cargo test --package clock-tui` or `cargo test --package xtask`.

## Repo shape
- Root is a Cargo workspace with two members: `clock-tui` (the published app crate) and `xtask` (generation helper).
- `clock-tui` exposes library `clock_tui` from `clock-tui/src/lib.rs` and binary `tclock` from `clock-tui/src/bin/main.rs`.
- CLI modes and clap parsing are centralized in `clock-tui/src/app.rs`; mode widgets are under `clock-tui/src/app/modes/`.
- `clock-tui/src/bin/main.rs` owns terminal raw/alternate-screen setup and the draw/key loop. Keep CLI parsing before alternate-screen setup so `--help` prints normally.

## Generated assets
- `cargo xtask` regenerates shell completions and the `tclock.1` manpage into `assets/gen` using the clap `App` definition. CI fails if `cargo xtask` changes `assets/gen`, so rerun it after changing CLI flags/subcommands/help text.
- `assets/gen` is tracked, which is what makes that check able to fail at all — it used to be in `.gitignore`, so `git diff --exit-code assets/gen` was always empty and the step passed unconditionally. Do not re-add it to `.gitignore`. Output is deterministic (no dates, no absolute paths), so tracking it does not produce spurious diffs.
- The release tarball ships these files as `completions/` and `man/`, taken from the tracked checkout rather than regenerated in the release job: the aarch64 job cross-compiles and cannot run `xtask`. `packaging/aur/PKGBUILD-bin` installs them into the per-shell directories Arch expects; Elvish and PowerShell have no vendor directory there and ship under `/usr/share/doc/`.

## Release / packaging
- `.github/workflows/release.yml` builds `tclock` release tarballs for `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`, creates a GitHub Release on `v*` tags, and publishes `clock-tui-bin` to AUR when `AUR_SSH_KEY` is configured.
- The upstream `clock-tui` AUR source package is maintained by someone else; this fork publishes only `clock-tui-bin`.
- The AUR template lives in `packaging/aur/PKGBUILD-bin`; keep `pkgver` in sync with `clock-tui/Cargo.toml` and leave sha256 values as `SKIP` between releases because the release workflow pins them.
- `clock-tui/Cargo.toml` has cargo-binstall metadata pointing at GitHub Release tarballs; if artifact names change, update that metadata too.

## Runtime gotchas
- Config is loaded from the first existing candidate in this order: absolute `$XDG_CONFIG_HOME/tclock/config.toml`, `~/.config/tclock/config.toml`, then `dirs::config_dir()/tclock/config.toml` as the OS-native fallback. Duplicate paths are removed; missing config is ignored, and invalid TOML prints an error then falls back to defaults.
- `theme.toml` sits beside `config.toml` and goes through the same resolver (`tclock_paths_from_dirs` in `clock-tui/src/config.rs`), so the two can never look in different places. It registers themes outside the built-in set; a registered name overrides a built-in. Registered themes join the `Shift+T` cycle on their own, appended after `widget_themes` in sorted order — sorted because the registry is a `HashMap` and cycle order must not vary per run. The selected theme is persisted in app-owned `state.toml` beside `config.toml`; keep mutable state out of `config.toml` so comments and formatting are never rewritten. Theme precedence is `--theme`, `TCLOCK_WIDGET_THEME`, persisted selection, then the first configured theme; a stale persisted name is ignored. A theme with an unparseable color is dropped and reported by name and role, leaving the rest of the file working. Contributor-facing detail: every theme-name comparison goes through `normalize_theme_name` (trim + Unicode lowercase); do not reintroduce `to_ascii_lowercase` or `eq_ignore_ascii_case`, which silently break accented names. User-facing guide is `docs/theme-registry.md`.
- Built-in themes are still a closed `match` in `ClockTheme::named`; `BUILTIN_THEMES` must be kept in step with it, since `--list-themes` derives from that constant rather than from the match.
- The main key bindings are in `clock-tui/src/bin/main.rs`: `q` exits, space pauses/resumes supported modes, and `c`/`w`/`t` switch to clock/stopwatch/timer. There is no countdown switch key in the main loop. Visible clock widgets can contribute character bindings through `[[clock.widgets.popup_actions]]`; these are tried before built-in mode switches (`q` remains reserved). Popup input is modal: `Esc` closes, arrows/PageUp/PageDown/Home/End and the mouse wheel scroll. Other clock-mode keys (`Shift+T` theme cycle, `g` widget-group cycle, `z` clock-only layout toggle, `Home`/`End` widget scroll) are forwarded to `App::on_key`, which dispatches them in `clock-tui/src/app.rs`.
- Clock widgets are config-only under `[[clock.widgets]]`, clock-mode only, implemented in `clock-tui/src/app/modes/clock_widget.rs`; widget commands and generic popup-action commands run from managed worker state, not from `Widget::render()`. Popup actions rerun the widget command plus configured `args` unless they provide a replacement `command`; the clock framework owns key routing/execution/modal UI while the command owns action semantics.
- An optional `group` on a widget makes it part of a set cycled with `g`; ungrouped widgets are always visible. Group membership is filtered in `ClockWidgets::render`, which is what sets `visible`, and `tick()` skips non-visible widgets — so a hidden group costs no subprocesses.

## Trabalhando neste repo
- **Não use `cd` para chegar à raiz do repo.** A sessão já começa em `/home/bruno/projetos/ratatui-usertui` e o diretório persiste entre chamadas do Bash; prefixar cada comando com `cd` só gasta tokens e pode disparar prompt de permissão. Se precisar sair da raiz (ler `../code-standards`, por exemplo), rode o comando com caminho absoluto em vez de trocar de diretório — a sessão avisa quando o `cwd` é resetado, e o próximo comando volta a assumir a raiz.
- **Antes de rodar um comando, procure a resposta no que já está no contexto.** Saída de `cargo test`, `git diff`, `git log` e leitura de arquivo desta mesma sessão continuam válidas enquanto nada tiver sido editado depois; repetir a verificação re-envia a conversa inteira e não descobre nada. Rode de novo só quando algo mudou desde a leitura anterior, ou quando a pergunta é sobre um estado que o comando anterior não cobria.

## Mostrador do relógio (`BricksFont`)
- **Nunca use meios blocos (`▀`, `▄`, `▁`, `▔`) no mostrador enquanto ele for desenhado por `BricksFont`.** A regra é do usuário e não é estética: meio bloco só alinha com a grade de células em parte das fontes de terminal, então o mesmo dígito sai íntegro num terminal e com costura visível noutro — e o ganho, comprimir 5 linhas de origem em 3 células, some quando o glifo não encosta na borda da célula. Só `█` (e espaço) podem aparecer. `renders_digits_with_full_blocks_only` em `clock-tui/src/clock_text/font/bricks.rs` é a guarda de regressão.
- O glifo é 6 colunas × 5 linhas em `size` 1, com traço de 2 colunas — a medida padrão, testada por `glyphs_are_six_columns_by_five_rows`. Uma tentativa de encolher para 4×5 (traço de 1 coluna) foi rejeitada por ficar fina demais; não reintroduza. `size` escala os dois eixos. Ao mexer nessas dimensões, atualize junto `CLOCK_GLYPH_COLUMNS`/`CLOCK_GLYPH_ROWS` em `clock-tui/src/app/modes/clock_widget.rs`, que é de onde saem o cálculo de `size` e a altura reservada para o relógio.

## Tests
- Focused unit tests exist in `clock-tui/src/config.rs`, `clock-tui/src/app.rs` and `clock-tui/src/app/modes/`; use Cargo’s standard filter, e.g. `cargo test clock_widget --package clock-tui`.
- All three bash widgets in `examples/widgets/` carry their own inline tests: `bash examples/widgets/<widget> --self-test` runs them with no network access and without reading the host — `tclock-system-health` in particular must not call `systemctl` or touch `/boot` under `--self-test`, or the test would pass or fail depending on the machine. Keep them inline and runnable rather than moving them to a harness the release tarball would not ship.
