use std::path::{Path, PathBuf};

use chrono::DateTime;
use chrono::Duration;
use chrono::Local;
use chrono_tz::Tz;
use clap::Subcommand;
use crossterm::event::KeyCode;
use ratatui::{
    layout::Rect,
    style::{Color, Style},
    text::{Line, Text},
    widgets::{Block, Borders, Clear, Paragraph, Widget, Wrap},
    Frame,
};

use self::modes::normalize_theme_name;
use self::modes::Clock;
use self::modes::Countdown;
use self::modes::Pause;
use self::modes::Stopwatch;
use self::modes::ThemeRegistry;
use self::modes::Timer;

mod mode_builder;
pub mod modes;
mod parsing;

use mode_builder::{build_countdown, build_timer, mode_from_config, ClockFlags};
use parsing::{
    parse_color, parse_datetime, parse_duration, parse_size, parse_theme_name, parse_timezone,
};

impl Default for Mode {
    /// Clock mode with everything left to the config file, which is what
    /// tclock starts in when neither the command line nor `[default] mode`
    /// names one.
    fn default() -> Self {
        Mode::Clock {
            no_date: false,
            millis: false,
            no_seconds: false,
            timezone: None,
        }
    }
}

#[derive(Clone, Debug, Subcommand)]
pub enum Mode {
    /// The clock mode displays the current time, the default mode.
    Clock {
        /// Custom timezone, for example "America/New_York"; uses the local timezone if not specified
        #[arg(short = 'z', long, value_parser = parse_timezone)]
        timezone: Option<Tz>,
        /// Do not show date
        #[arg(short = 'D', long, action)]
        no_date: bool,
        /// Do not show seconds
        #[arg(short = 'S', long, action)]
        no_seconds: bool,
        /// Show fractional seconds
        #[arg(short, long, action)]
        millis: bool,
    },
    /// The timer mode displays the remaining time until the timer is finished.
    Timer {
        /// Initial duration for timer, value can be 10s for 10 seconds, 1m for 1 minute, etc.
        /// Also accepts multiple duration values and runs the timers sequentially, eg. 25m 5m
        #[arg(short, long = "duration", value_parser = parse_duration, num_args = 1.., default_value = "5m")]
        durations: Vec<Duration>,

        /// Set the title for the timer; accepts multiple titles corresponding to each duration
        #[arg(short, long = "title", num_args = 0..)]
        titles: Vec<String>,

        /// Restart the timer when timer is over
        #[arg(long, short, action)]
        repeat: bool,

        /// Hide fractional seconds
        #[arg(long = "no-millis", short = 'M', action)]
        no_millis: bool,

        /// Start the timer paused
        #[arg(long = "paused", short = 'P', action)]
        paused: bool,

        /// Auto quit when time is up
        #[arg(long = "quit", short = 'Q', action)]
        auto_quit: bool,

        /// Command to run when the timer ends
        #[arg(long, short, num_args = 1.., allow_hyphen_values = true)]
        execute: Vec<String>,
    },
    /// The stopwatch mode displays the elapsed time since it was started.
    Stopwatch,
    /// The countdown timer mode shows the duration to a specific time
    Countdown {
        /// The target time to countdown to, eg. "2023-01-01", "20:00", "2022-12-25 20:00:00" or "2022-12-25T20:00:00-04:00"
        #[arg(long, short, value_parser = parse_datetime)]
        time: DateTime<Local>,

        /// Title or description for countdown show in header
        #[arg(long, short = 'T')]
        title: Option<String>,

        /// Continue counting down after passing the target time
        #[arg(long = "continue", short = 'c', action)]
        continue_on_zero: bool,

        /// Reverse the countdown, a.k.a. countup
        #[arg(long, short, action)]
        reverse: bool,

        /// Show fractional seconds
        #[arg(short, long, action)]
        millis: bool,
    },
}

use crate::config::{Config, ThemeFile};

const DEFAULT_CLOCK_SIZE: u16 = 1;
pub(crate) const DEFAULT_TIMER_WORK_MINUTES: i64 = 25;
pub(crate) const DEFAULT_TIMER_BREAK_MINUTES: i64 = 5;
const WIDGET_THEME_ENV: &str = "TCLOCK_WIDGET_THEME";
const HELP_TITLE: &str = " Atalhos ";

#[derive(clap::Parser, Default)]
#[command(name = "tclock", about = "A clock app in terminal", long_about = None)]
pub struct App {
    #[command(subcommand)]
    pub mode: Option<Mode>,
    /// Foreground color of the clock, possible values are:
    ///     a) Any one of: Black, Red, Green, Yellow, Blue, Magenta, Cyan, Gray, DarkGray, LightRed, LightGreen, LightYellow, LightBlue, LightMagenta, LightCyan, White.
    ///     b) Hexadecimal color code: #RRGGBB.
    #[arg(short, long, value_parser = parse_color)]
    pub color: Option<Color>,
    /// Size of the clock, should be a positive integer (>=1).
    #[arg(short, long, value_parser = parse_size)]
    pub size: Option<u16>,

    /// Initial clock/widget theme, for example "default", "evangelion", or "nerv", plus anything registered in theme.toml. Falls back to TCLOCK_WIDGET_THEME, the last Shift+T selection, then config.
    #[arg(long, value_parser = parse_theme_name)]
    pub theme: Option<String>,

    /// Print every theme name this binary can render, built-in and registered, then exit.
    #[arg(long, action)]
    pub list_themes: bool,

    #[arg(skip)]
    theme_state_path: Option<PathBuf>,
    #[arg(skip)]
    clock: Option<Clock>,
    #[arg(skip)]
    timer: Option<Timer>,
    #[arg(skip)]
    stopwatch: Option<Stopwatch>,
    #[arg(skip)]
    countdown: Option<Countdown>,
    #[arg(skip)]
    help_visible: bool,
    #[arg(skip)]
    help_scroll: u16,
}

impl App {
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = Some(mode);
        self.init_app();
    }

    pub fn init_app(&mut self) {
        let config = Config::load();
        let theme_state_path = Config::state_path();
        let persisted_theme = theme_state_path
            .as_deref()
            .and_then(Config::load_selected_theme);
        self.theme_state_path = theme_state_path;

        self.clock = None;
        self.timer = None;
        self.stopwatch = None;
        self.countdown = None;

        self.apply_defaults(config.as_ref());

        let style = Style::default().fg(self.color.unwrap_or(Color::Green));
        let size = self.size.unwrap_or(DEFAULT_CLOCK_SIZE);
        let mode = self.mode.clone().unwrap_or_default();

        match mode {
            Mode::Clock {
                no_date,
                no_seconds,
                millis,
                timezone,
            } => {
                self.clock = Some(self.build_clock(
                    config.as_ref(),
                    persisted_theme.as_deref(),
                    size,
                    style,
                    ClockFlags {
                        no_date,
                        no_seconds,
                        millis,
                        timezone,
                    },
                ))
            }
            Mode::Timer { .. } => {
                self.timer = Some(build_timer(config.as_ref(), size, style, mode))
            }
            Mode::Stopwatch => self.stopwatch = Some(Stopwatch::new(size, style)),
            Mode::Countdown { .. } => {
                self.countdown = Some(build_countdown(config.as_ref(), size, style, mode))
            }
        }
    }

    /// Fills in what the command line left unset from the config file, so the
    /// steps after this read one resolved value instead of each re-deciding
    /// between a flag, a config key and a built-in default.
    fn apply_defaults(&mut self, config: Option<&Config>) {
        let default_config = config.map(|c| &c.default);

        if self.mode.is_none() {
            self.mode = default_config.map(|c| mode_from_config(&c.mode, config));
        }
        if self.color.is_none() {
            self.color = Some(
                default_config
                    .map(|c| parse_color(&c.color).unwrap_or(Color::Green))
                    .unwrap_or(Color::Green),
            );
        }
        if self.size.is_none() {
            self.size = Some(
                default_config
                    .map(|c| c.size)
                    .filter(|size| *size > 0)
                    .unwrap_or(DEFAULT_CLOCK_SIZE),
            );
        }
    }

    fn build_clock(
        &self,
        config: Option<&Config>,
        persisted_theme: Option<&str>,
        size: u16,
        style: Style,
        flags: ClockFlags,
    ) -> Clock {
        let clock_config = config.map(|c| &c.clock);

        // Themes registered in theme.toml, on top of the built-ins. A rejected
        // theme is reported and skipped rather than aborting: the clock still
        // has to draw.
        let (registry, errors) = ThemeRegistry::from_file(&ThemeFile::load());
        for error in errors {
            eprintln!("tclock: {error}");
        }

        let widget_themes = resolve_widget_themes(
            self.theme.as_deref(),
            std::env::var(WIDGET_THEME_ENV).ok().as_deref(),
            persisted_theme,
            clock_config
                .map(|c| c.widget_themes.clone())
                .unwrap_or_default(),
            registry.registered_names(),
        );

        let mut clock = Clock::new(
            size,
            style,
            !flags.no_date && clock_config.map(|c| c.show_date).unwrap_or(true),
            flags.millis || clock_config.map(|c| c.show_millis).unwrap_or(false),
            !flags.no_seconds && clock_config.map(|c| c.show_seconds).unwrap_or(true),
            flags
                .timezone
                .or_else(|| clock_config.and_then(|c| c.timezone)),
            clock_config.map(|c| c.widgets.clone()).unwrap_or_default(),
            widget_themes,
        );
        clock.set_theme_registry(registry);
        clock
    }

    pub fn ui(&mut self, f: &mut Frame) {
        if let Some(ref mut w) = self.clock {
            w.render(f.area(), f.buffer_mut());
        } else if let Some(ref w) = self.timer {
            f.render_widget(w, f.area());
        } else if let Some(ref w) = self.stopwatch {
            f.render_widget(w, f.area());
        } else if let Some(ref w) = self.countdown {
            f.render_widget(w, f.area());
        }
        self.render_help(f);
    }

    pub fn tick(&mut self) {
        if let Some(ref mut w) = self.clock {
            w.tick();
        }
    }

    pub fn on_key(&mut self, key: KeyCode) {
        let Some(clock) = self.clock.as_mut() else {
            self.forward_key_to_running_mode(key);
            return;
        };

        match key {
            KeyCode::Char('T') => Self::cycle_theme(clock, self.theme_state_path.as_deref()),
            KeyCode::Char('g') => clock.cycle_widget_group(),
            KeyCode::Char('z') => clock.toggle_widgets(),
            KeyCode::Home => clock.scroll_active_widget_to_top(),
            KeyCode::End => clock.scroll_active_widget_to_bottom(),
            _ => {}
        }
    }

    pub fn toggle_help(&mut self) {
        self.help_visible = !self.help_visible;
        if !self.help_visible {
            self.help_scroll = 0;
        }
    }

    pub fn has_help_open(&self) -> bool {
        self.help_visible
    }

    pub fn on_help_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Esc | KeyCode::Char('?') => self.toggle_help(),
            KeyCode::Up => self.help_scroll = self.help_scroll.saturating_sub(1),
            KeyCode::Down => self.help_scroll = self.help_scroll.saturating_add(1),
            KeyCode::PageUp => self.help_scroll = self.help_scroll.saturating_sub(10),
            KeyCode::PageDown => self.help_scroll = self.help_scroll.saturating_add(10),
            KeyCode::Home => self.help_scroll = 0,
            KeyCode::End => self.help_scroll = u16::MAX,
            _ => {}
        }
    }

    fn render_help(&mut self, f: &mut Frame) {
        if !self.help_visible {
            return;
        }

        let area = f.area();
        let popup = help_popup_area(area);
        f.render_widget(Clear, popup);
        let block = Block::default()
            .title(HELP_TITLE)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));
        let inner = block.inner(popup);
        f.render_widget(block, popup);
        let max_scroll = help_content_height(inner.width)
            .saturating_sub(usize::from(inner.height))
            .min(usize::from(u16::MAX)) as u16;
        self.help_scroll = self.help_scroll.min(max_scroll);
        Paragraph::new(help_text())
            .style(Style::default().fg(Color::White))
            .wrap(Wrap { trim: false })
            .scroll((self.help_scroll, 0))
            .render(inner, f.buffer_mut());
    }

    pub fn on_help_scroll(&mut self, delta: i16) {
        let key = if delta.is_negative() {
            KeyCode::Up
        } else {
            KeyCode::Down
        };
        for _ in 0..delta.unsigned_abs() {
            self.on_help_key(key);
        }
    }

    /// Clock mode owns none of the pause/resume keys, so they only reach the
    /// mode that is actually running.
    fn forward_key_to_running_mode(&mut self, key: KeyCode) {
        if let Some(timer) = self.timer.as_mut() {
            handle_key(timer, key);
        } else if let Some(stopwatch) = self.stopwatch.as_mut() {
            handle_key(stopwatch, key);
        }
    }

    /// Cycles to the next theme and persists it. A failed write is reported in
    /// the popup rather than swallowed: the theme still changed for this run,
    /// but it will not come back on the next one.
    fn cycle_theme(clock: &mut Clock, state_path: Option<&Path>) {
        let Some(theme) = clock.cycle_widget_theme() else {
            return;
        };
        let saved =
            state_path.is_some_and(|path| Config::save_selected_theme(path, &theme).is_ok());
        if !saved {
            clock.mark_theme_not_saved();
        }
    }

    pub fn open_widget_popup_action(&mut self, key: KeyCode) -> bool {
        let KeyCode::Char(key) = key else {
            return false;
        };
        self.clock
            .as_mut()
            .is_some_and(|clock| clock.open_widget_popup_action(key))
    }

    pub fn on_widget_popup_key(&mut self, key: KeyCode) {
        let Some(clock) = self.clock.as_mut() else {
            return;
        };
        match key {
            KeyCode::Esc => clock.close_widget_popup(),
            KeyCode::Up => clock.scroll_widget_popup(-1),
            KeyCode::Down => clock.scroll_widget_popup(1),
            KeyCode::PageUp => clock.scroll_widget_popup(-10),
            KeyCode::PageDown => clock.scroll_widget_popup(10),
            KeyCode::Home => clock.scroll_active_widget_to_top(),
            KeyCode::End => clock.scroll_active_widget_to_bottom(),
            _ => {}
        }
    }

    pub fn on_mouse_scroll(&mut self, column: u16, row: u16, delta: i16) {
        if let Some(w) = self.clock.as_mut() {
            w.scroll_widget_at(column, row, delta);
        }
    }

    pub fn has_widget_popup_open(&self) -> bool {
        self.clock
            .as_ref()
            .is_some_and(Clock::has_widget_popup_open)
    }

    pub fn is_ended(&self) -> bool {
        if let Some(ref w) = self.timer {
            return w.is_finished();
        }
        false
    }

    pub fn on_exit(&self) {
        if let Some(ref w) = self.stopwatch {
            println!("Stopwatch time: {}", w.get_display_time());
        }
    }
}

fn help_popup_area(area: Rect) -> Rect {
    let width = area.width.saturating_sub(4).clamp(1, 72);
    let height = area.height.saturating_sub(4).clamp(1, 20);
    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    }
}

fn help_text() -> Text<'static> {
    Text::from(vec![
        Line::from("RELÓGIO"),
        Line::from("  q             sair"),
        Line::from("  c             relógio"),
        Line::from("  w             cronômetro"),
        Line::from("  t             timer"),
        Line::from("  Espaço        pausar / continuar"),
        Line::from(""),
        Line::from("WIDGETS"),
        Line::from("  T             trocar tema"),
        Line::from("  g             trocar grupo"),
        Line::from("  z             mostrar só o relógio"),
        Line::from("  Home / End    início / fim do widget"),
        Line::from("  u / p / d     ações dos widgets"),
        Line::from(""),
        Line::from("PAINÉIS"),
        Line::from("  ?             abrir / fechar esta ajuda"),
        Line::from("  Esc           fechar painel"),
        Line::from("  ↑ ↓ PgUp PgDn rolar"),
    ])
}

fn help_content_height(width: u16) -> usize {
    let width = usize::from(width.max(1));
    help_text()
        .lines
        .iter()
        .map(|line| line.width().max(1).div_ceil(width))
        .sum()
}

fn handle_key<T: Pause>(widget: &mut T, key: KeyCode) {
    if let KeyCode::Char(' ') = key {
        widget.toggle_paused()
    }
}

/// The Shift+T cycle: what `widget_themes` configures, then every theme
/// registered in theme.toml that is not already in it, then the explicitly
/// requested theme moved to the front.
///
/// Registered themes join the cycle on their own so that registering a theme is
/// the only step needed to reach it. Requiring the name in two files would make
/// theme.toml a declaration that does nothing by itself, and the failure — a
/// theme that exists but never appears — gives no hint about the second file.
///
/// `registered_themes` must arrive in a stable order; the registry sorts it,
/// because it is backed by a hash map and cycle order cannot change per run.
fn resolve_widget_themes(
    cli_theme: Option<&str>,
    env_theme: Option<&str>,
    persisted_theme: Option<&str>,
    configured_themes: Vec<String>,
    registered_themes: Vec<String>,
) -> Vec<String> {
    let mut themes = configured_themes;
    for registered in registered_themes {
        let already_listed = themes
            .iter()
            .any(|theme| normalize_theme_name(theme) == normalize_theme_name(&registered));
        if !already_listed {
            themes.push(registered);
        }
    }

    let requested = cli_theme
        .or(env_theme)
        .map(str::trim)
        .filter(|theme| !theme.is_empty());
    let Some(requested) = requested else {
        if let Some(index) = persisted_theme.and_then(|persisted| {
            themes
                .iter()
                .position(|theme| normalize_theme_name(theme) == normalize_theme_name(persisted))
        }) {
            themes.rotate_left(index);
        }
        return themes;
    };

    let mut ordered = Vec::with_capacity(themes.len() + 1);
    ordered.push(requested.to_string());
    for theme in themes {
        if normalize_theme_name(&theme) != normalize_theme_name(requested) {
            ordered.push(theme);
        }
    }
    ordered
}

/// Every theme name tclock can render, built-in plus registered in theme.toml,
/// with the file's own parse errors surfaced rather than silently dropped.
///
/// A registry that lives in a file the binary reads at startup needs a way to
/// answer "did my theme register?" — without it, a typo in theme.toml is
/// indistinguishable from a theme that renders exactly like the default.
pub fn list_theme_names() -> (Vec<String>, Vec<String>) {
    let (registry, errors) = ThemeRegistry::from_file(&ThemeFile::load());
    (registry.known_names(), errors)
}

#[cfg(test)]
mod tests;
