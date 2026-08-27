use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use chrono::DateTime;
use chrono::Duration;
use chrono::Local;
use chrono::LocalResult;
use chrono::NaiveDate;
use chrono::NaiveDateTime;
use chrono::NaiveTime;
use chrono::TimeZone;
use chrono_tz::Tz;
use clap::Subcommand;
use crossterm::event::KeyCode;
use ratatui::{
    style::{Color, Style},
    Frame,
};
use regex::Regex;

use self::modes::normalize_theme_name;
use self::modes::Clock;
use self::modes::Countdown;
use self::modes::DurationFormat;
use self::modes::Pause;
use self::modes::Stopwatch;
use self::modes::ThemeRegistry;
use self::modes::Timer;

pub mod modes;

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

use crate::config::{Config, ThemeFile, TimerConfig};

const DEFAULT_CLOCK_SIZE: u16 = 1;
const DEFAULT_TIMER_WORK_MINUTES: i64 = 25;
const DEFAULT_TIMER_BREAK_MINUTES: i64 = 5;
const WIDGET_THEME_ENV: &str = "TCLOCK_WIDGET_THEME";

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

fn handle_key<T: Pause>(widget: &mut T, key: KeyCode) {
    if let KeyCode::Char(' ') = key {
        widget.toggle_paused()
    }
}

fn default_timer_config_durations() -> Vec<Duration> {
    vec![
        Duration::minutes(DEFAULT_TIMER_WORK_MINUTES),
        Duration::minutes(DEFAULT_TIMER_BREAK_MINUTES),
    ]
}

fn configured_timer_durations(config: &TimerConfig) -> Vec<Duration> {
    let durations = config
        .durations
        .iter()
        .filter_map(|duration| parse_duration(duration).ok())
        .collect::<Vec<_>>();

    if durations.is_empty() {
        default_timer_config_durations()
    } else {
        durations
    }
}

fn duration_regex() -> &'static Regex {
    static DURATION_REGEX: OnceLock<Regex> = OnceLock::new();
    DURATION_REGEX.get_or_init(|| Regex::new(r"^(\d+)([smhdSMHD])$").expect("valid duration regex"))
}

fn hex_color_regex() -> &'static Regex {
    static HEX_COLOR_REGEX: OnceLock<Regex> = OnceLock::new();
    HEX_COLOR_REGEX.get_or_init(|| Regex::new(r"^#([0-9a-f]{6})$").expect("valid color regex"))
}

fn parse_duration(s: &str) -> Result<Duration, String> {
    let cap = duration_regex()
        .captures(s)
        .ok_or_else(|| format!("{} is not a valid duration", s))?;

    let num = cap
        .get(1)
        .expect("duration regex captures number")
        .as_str()
        .parse::<i64>()
        .map_err(|_| format!("Duration is too large: {}", s))?;
    let unit = cap.get(2).unwrap().as_str().to_lowercase();

    let duration = match unit.as_str() {
        "s" => Duration::try_seconds(num),
        "m" => Duration::try_minutes(num),
        "h" => Duration::try_hours(num),
        "d" => Duration::try_days(num),
        _ => return Err(format!("Invalid duration: {}", s)),
    };

    duration.ok_or_else(|| format!("Duration is too large: {}", s))
}

fn parse_size(s: &str) -> Result<u16, String> {
    let size = s
        .parse::<u16>()
        .map_err(|_| format!("Invalid clock size: {}", s))?;

    if size == 0 {
        Err("Clock size must be at least 1".to_string())
    } else {
        Ok(size)
    }
}

fn parse_theme_name(value: &str) -> Result<String, String> {
    let theme = value.trim();
    if theme.is_empty() {
        Err("theme must not be empty".to_string())
    } else {
        Ok(theme.to_string())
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

/// Accepts a color name, `#RRGGBB`, or a 256-palette index written as
/// `colour171`, `color171` or a bare `171`.
///
/// The indexed forms exist because the sixteen named colors are remapped by
/// the client terminal's scheme: the same `blue` that is legible under one
/// scheme can land a few points from the background under another, and nothing
/// here can tell which case it is in. An index or a hex triplet is absolute.
/// The `Mode::Clock` flags that came from the command line, grouped so
/// `build_clock` takes one argument instead of four in a row that a caller
/// could silently transpose.
struct ClockFlags {
    no_date: bool,
    no_seconds: bool,
    millis: bool,
    timezone: Option<Tz>,
}

/// The mode named by `[default] mode`, with that mode's own config section
/// supplying its starting values.
fn mode_from_config(name: &str, config: Option<&Config>) -> Mode {
    match name {
        "timer" => timer_mode_from_config(config),
        "stopwatch" => Mode::Stopwatch,
        "countdown" => countdown_mode_from_config(config),
        _ => clock_mode_from_config(config),
    }
}

fn timer_mode_from_config(config: Option<&Config>) -> Mode {
    let timer = config.map(|c| &c.timer);
    Mode::Timer {
        durations: timer
            .map(configured_timer_durations)
            .unwrap_or_else(default_timer_config_durations),
        titles: timer.map(|c| c.titles.clone()).unwrap_or_default(),
        repeat: timer.map(|c| c.repeat).unwrap_or(false),
        no_millis: !timer.map(|c| c.show_millis).unwrap_or(true),
        paused: timer.map(|c| c.start_paused).unwrap_or(false),
        auto_quit: timer.map(|c| c.auto_quit).unwrap_or(false),
        execute: timer.map(|c| c.execute.clone()).unwrap_or_default(),
    }
}

fn countdown_mode_from_config(config: Option<&Config>) -> Mode {
    let countdown = config.map(|c| &c.countdown);
    Mode::Countdown {
        time: countdown
            .and_then(|c| c.time.as_ref())
            .and_then(|time| parse_datetime(time).ok())
            .unwrap_or_else(Local::now),
        title: countdown.and_then(|c| c.title.clone()),
        continue_on_zero: countdown.map(|c| c.continue_on_zero).unwrap_or(false),
        reverse: countdown.map(|c| c.reverse).unwrap_or(false),
        millis: countdown.map(|c| c.show_millis).unwrap_or(false),
    }
}

fn clock_mode_from_config(config: Option<&Config>) -> Mode {
    let clock = config.map(|c| &c.clock);
    Mode::Clock {
        no_date: !clock.map(|c| c.show_date).unwrap_or(true),
        millis: clock.map(|c| c.show_millis).unwrap_or(false),
        no_seconds: !clock.map(|c| c.show_seconds).unwrap_or(true),
        timezone: clock.and_then(|c| c.timezone),
    }
}

/// A command-line flag turns its feature on; the config key is the default
/// when the flag is absent. So every field is `flag || configured`, never the
/// flag alone, which would make `[timer] repeat = true` unreachable.
fn build_timer(config: Option<&Config>, size: u16, style: Style, mode: Mode) -> Timer {
    let Mode::Timer {
        durations,
        titles,
        repeat,
        no_millis,
        paused,
        auto_quit,
        execute,
    } = mode
    else {
        unreachable!("build_timer is only called for Mode::Timer")
    };
    let timer = config.map(|c| &c.timer);

    Timer::new(
        size,
        style,
        durations,
        titles,
        repeat || timer.map(|c| c.repeat).unwrap_or(false),
        if no_millis {
            DurationFormat::HourMinSec
        } else {
            DurationFormat::HourMinSecDeci
        },
        paused || timer.map(|c| c.start_paused).unwrap_or(false),
        auto_quit || timer.map(|c| c.auto_quit).unwrap_or(false),
        execute,
    )
}

fn build_countdown(config: Option<&Config>, size: u16, style: Style, mode: Mode) -> Countdown {
    let Mode::Countdown {
        time,
        title,
        continue_on_zero,
        reverse,
        millis,
    } = mode
    else {
        unreachable!("build_countdown is only called for Mode::Countdown")
    };
    let countdown = config.map(|c| &c.countdown);

    Countdown {
        size,
        style,
        time,
        title,
        continue_on_zero: continue_on_zero
            || countdown.map(|c| c.continue_on_zero).unwrap_or(false),
        reverse: reverse || countdown.map(|c| c.reverse).unwrap_or(false),
        format: if millis || countdown.map(|c| c.show_millis).unwrap_or(false) {
            DurationFormat::HourMinSecDeci
        } else {
            DurationFormat::HourMinSec
        },
    }
}

pub(crate) fn parse_color(s: &str) -> Result<Color, String> {
    let s = s.to_lowercase();
    let s = s.trim();

    if let Some(index) = s
        .strip_prefix("colour")
        .or_else(|| s.strip_prefix("color"))
        .or(Some(s))
        .filter(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
    {
        return index
            .parse::<u8>()
            .map(Color::Indexed)
            .map_err(|_| format!("Invalid palette index: {s} (valid range is 0-255)"));
    }

    match s {
        "black" => Ok(Color::Black),
        "red" => Ok(Color::Red),
        "green" => Ok(Color::Green),
        "yellow" => Ok(Color::Yellow),
        "blue" => Ok(Color::Blue),
        "magenta" => Ok(Color::Magenta),
        "cyan" => Ok(Color::Cyan),
        "gray" => Ok(Color::Gray),
        "darkgray" => Ok(Color::DarkGray),
        "lightred" => Ok(Color::LightRed),
        "lightgreen" => Ok(Color::LightGreen),
        "lightyellow" => Ok(Color::LightYellow),
        "lightblue" => Ok(Color::LightBlue),
        "lightmagenta" => Ok(Color::LightMagenta),
        "lightcyan" => Ok(Color::LightCyan),
        "white" => Ok(Color::White),
        s => {
            let cap = hex_color_regex()
                .captures(s)
                .ok_or_else(|| format!("Invalid color: {}", s))?;
            let hex = cap.get(1).expect("color regex captures hex value").as_str();
            let r = u8::from_str_radix(&hex[0..2], 16)
                .map_err(|error| format!("Invalid red channel in color {}: {}", s, error))?;
            let g = u8::from_str_radix(&hex[2..4], 16)
                .map_err(|error| format!("Invalid green channel in color {}: {}", s, error))?;
            let b = u8::from_str_radix(&hex[4..], 16)
                .map_err(|error| format!("Invalid blue channel in color {}: {}", s, error))?;
            Ok(Color::Rgb(r, g, b))
        }
    }
}

fn local_datetime(date_time: NaiveDateTime) -> Result<DateTime<Local>, String> {
    match Local.from_local_datetime(&date_time) {
        LocalResult::Single(date_time) => Ok(date_time),
        LocalResult::Ambiguous(_, _) => Err(format!("Ambiguous local time: {}", date_time)),
        LocalResult::None => Err(format!("Invalid local time: {}", date_time)),
    }
}

fn parse_datetime(s: &str) -> Result<DateTime<Local>, String> {
    let s = s.trim();
    let today = Local::now().date_naive();

    let time = NaiveTime::parse_from_str(s, "%H:%M");
    if let Ok(time) = time {
        let time = NaiveDateTime::new(today, time);
        return local_datetime(time);
    }

    let time = NaiveTime::parse_from_str(s, "%H:%M:%S");
    if let Ok(time) = time {
        let time = NaiveDateTime::new(today, time);
        return local_datetime(time);
    }

    let date = NaiveDate::parse_from_str(s, "%Y-%m-%d");
    if let Ok(date) = date {
        let time = NaiveDateTime::new(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap());
        return local_datetime(time);
    }

    let date_time = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S");
    if let Ok(date_time) = date_time {
        return local_datetime(date_time);
    }

    let rfc_time = DateTime::parse_from_rfc3339(s);
    if let Ok(rfc_time) = rfc_time {
        return Ok(rfc_time.with_timezone(&Local));
    }

    Err("Invalid time format".to_string())
}

fn parse_timezone(s: &str) -> Result<Tz, String> {
    s.parse::<Tz>().map_err(|error| error.to_string())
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
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::config::{ClockWidgetConfig, ClockWidgetPopupActionConfig, WidgetPosition};
    use clap::Parser;
    use ratatui::{buffer::Buffer, layout::Rect};

    fn temporary_state_path() -> PathBuf {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir()
            .join(format!(
                "clock-tui-app-state-test-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ))
            .join("state.toml")
    }

    #[test]
    fn parse_duration_accepts_supported_units() {
        assert_eq!(parse_duration("10s").unwrap(), Duration::seconds(10));
        assert_eq!(parse_duration("5M").unwrap(), Duration::minutes(5));
        assert_eq!(parse_duration("2h").unwrap(), Duration::hours(2));
        assert_eq!(parse_duration("1D").unwrap(), Duration::days(1));
    }

    #[test]
    fn parse_duration_rejects_invalid_or_overflowing_values() {
        assert!(parse_duration("10").is_err());
        assert!(parse_duration("abc").is_err());
        assert!(parse_duration("999999999999999999999999999999999999999d").is_err());
    }

    #[test]
    fn configured_timer_durations_falls_back_when_all_values_are_invalid() {
        let config = TimerConfig {
            durations: vec!["bad".to_string()],
            ..TimerConfig::default()
        };

        assert_eq!(
            configured_timer_durations(&config),
            default_timer_config_durations()
        );
    }

    #[test]
    fn parse_size_rejects_zero() {
        assert_eq!(parse_size("1"), Ok(1));
        assert!(parse_size("0").is_err());
    }

    #[test]
    fn parse_color_accepts_names_and_hex_values() {
        assert_eq!(parse_color("LightCyan"), Ok(Color::LightCyan));
        assert_eq!(parse_color("#e63946"), Ok(Color::Rgb(230, 57, 70)));
        assert_eq!(parse_color("colour171"), Ok(Color::Indexed(171)));
        assert_eq!(parse_color("color171"), Ok(Color::Indexed(171)));
        assert_eq!(parse_color("171"), Ok(Color::Indexed(171)));
        assert_eq!(parse_color("COLOUR0"), Ok(Color::Indexed(0)));
        assert_eq!(parse_color("255"), Ok(Color::Indexed(255)));
        // 256 is out of the palette, and must not silently wrap to 0.
        assert!(parse_color("256").is_err());
        assert!(parse_color("colour999").is_err());
        // Names still win over the numeric path.
        assert_eq!(parse_color("red"), Ok(Color::Red));
        assert!(parse_color("#xyzxyz").is_err());
    }

    #[test]
    fn app_accepts_theme_option() {
        let app = App::try_parse_from(["tclock", "--theme", "nerv"]).unwrap();

        assert_eq!(app.theme.as_deref(), Some("nerv"));
        assert!(App::try_parse_from(["tclock", "--theme", ""]).is_err());
    }

    #[test]
    fn parse_datetime_accepts_dates_and_rejects_invalid_values() {
        assert!(parse_datetime("2026-01-01").is_ok());
        assert!(parse_datetime("not a date").is_err());
    }

    #[test]
    fn parse_timezone_reports_invalid_names() {
        assert!(parse_timezone("America/New_York").is_ok());
        assert!(parse_timezone("Nowhere/Missing").is_err());
    }

    #[test]
    fn uppercase_t_cycles_clock_theme_and_lowercase_t_does_not() {
        let state_path = temporary_state_path();
        let clock = Clock::new(
            DEFAULT_CLOCK_SIZE,
            Style::default(),
            true,
            false,
            true,
            None,
            Vec::new(),
            vec!["default".to_string(), "nerv".to_string()],
        );
        let mut app = App {
            mode: Some(Mode::Clock {
                timezone: None,
                no_date: false,
                no_seconds: false,
                millis: false,
            }),
            color: None,
            size: None,
            theme: None,
            list_themes: false,
            theme_state_path: Some(state_path.clone()),
            clock: Some(clock),
            timer: None,
            stopwatch: None,
            countdown: None,
        };

        app.on_key(KeyCode::Char('T'));
        let clock = app.clock.as_ref().expect("clock mode remains active");
        assert_eq!(clock.current_widget_theme_for_test(), "nerv");
        assert_eq!(
            clock.current_theme_for_test().clock_style.fg,
            Some(Color::Indexed(196))
        );
        assert_eq!(
            Config::load_selected_theme(&state_path).as_deref(),
            Some("nerv")
        );

        app.on_key(KeyCode::Char('t'));
        assert_eq!(
            app.clock
                .as_ref()
                .expect("clock mode remains active")
                .current_widget_theme_for_test(),
            "nerv"
        );

        std::fs::remove_dir_all(state_path.parent().unwrap()).unwrap();
    }

    #[test]
    fn z_toggles_the_clock_only_layout() {
        let clock = Clock::new(
            DEFAULT_CLOCK_SIZE,
            Style::default(),
            true,
            false,
            true,
            None,
            Vec::new(),
            vec!["default".to_string()],
        );
        let mut app = App {
            mode: Some(Mode::Clock {
                timezone: None,
                no_date: false,
                no_seconds: false,
                millis: false,
            }),
            color: None,
            size: None,
            theme: None,
            list_themes: false,
            theme_state_path: None,
            clock: Some(clock),
            timer: None,
            stopwatch: None,
            countdown: None,
        };

        assert!(app.clock.as_ref().unwrap().widgets_visible_for_test());
        app.on_key(KeyCode::Char('z'));
        assert!(!app.clock.as_ref().unwrap().widgets_visible_for_test());
        app.on_key(KeyCode::Char('z'));
        assert!(app.clock.as_ref().unwrap().widgets_visible_for_test());
    }

    #[test]
    fn clock_routes_arbitrary_widget_popup_keys_and_escape_closes() {
        let widget = ClockWidgetConfig {
            title: Some("Diagnostics".to_string()),
            command: vec!["printf".to_string()],
            popup_actions: vec![ClockWidgetPopupActionConfig {
                key: 'x',
                label: Some("inspect".to_string()),
                title: None,
                command: Vec::new(),
                args: vec!["details".to_string()],
                timeout_secs: None,
            }],
            refresh_secs: 900,
            timeout_secs: 30,
            position: WidgetPosition::Auto,
            group: None,
        };
        let mut clock = Clock::new(
            DEFAULT_CLOCK_SIZE,
            Style::default(),
            true,
            false,
            true,
            None,
            vec![widget],
            vec!["default".to_string()],
        );
        let area = Rect::new(0, 0, 80, 24);
        let mut buffer = Buffer::empty(area);
        clock.render(area, &mut buffer);
        let mut app = App {
            mode: Some(Mode::Clock {
                timezone: None,
                no_date: false,
                no_seconds: false,
                millis: false,
            }),
            color: None,
            size: None,
            theme: None,
            list_themes: false,
            theme_state_path: None,
            clock: Some(clock),
            timer: None,
            stopwatch: None,
            countdown: None,
        };

        assert!(app.open_widget_popup_action(KeyCode::Char('x')));
        assert!(app.has_widget_popup_open());
        app.on_widget_popup_key(KeyCode::Esc);
        assert!(!app.has_widget_popup_open());
        assert!(!app.open_widget_popup_action(KeyCode::F(1)));
    }

    #[test]
    fn theme_precedence_reorders_widget_themes() {
        let builtins = || {
            vec![
                "default".to_string(),
                "evangelion".to_string(),
                "nerv".to_string(),
            ]
        };

        assert_eq!(
            resolve_widget_themes(None, None, None, builtins(), Vec::new()),
            vec!["default", "evangelion", "nerv"]
        );
        assert_eq!(
            resolve_widget_themes(None, Some("nerv"), None, builtins(), Vec::new()),
            vec!["nerv", "default", "evangelion"]
        );
        assert_eq!(
            resolve_widget_themes(None, None, Some("nerv"), builtins(), Vec::new()),
            vec!["nerv", "default", "evangelion"]
        );
        assert_eq!(
            resolve_widget_themes(None, None, Some("evangelion"), builtins(), Vec::new()),
            vec!["evangelion", "nerv", "default"]
        );
        assert_eq!(
            resolve_widget_themes(
                None,
                Some("evangelion"),
                Some("nerv"),
                builtins(),
                Vec::new(),
            ),
            vec!["evangelion", "default", "nerv"]
        );
        assert_eq!(
            resolve_widget_themes(None, None, Some("missing"), builtins(), Vec::new()),
            vec!["default", "evangelion", "nerv"]
        );
        assert_eq!(
            resolve_widget_themes(Some("default"), Some("nerv"), None, builtins(), Vec::new(),),
            vec!["default", "evangelion", "nerv"]
        );
        assert_eq!(
            resolve_widget_themes(
                Some("eva"),
                None,
                None,
                vec!["default".to_string()],
                Vec::new(),
            ),
            vec!["eva", "default"]
        );
    }

    #[test]
    fn registered_themes_join_the_cycle_after_the_configured_ones() {
        let configured = vec!["default".to_string(), "nerv".to_string()];
        let registered = vec!["flexoki".to_string(), "gruvbox".to_string()];

        assert_eq!(
            resolve_widget_themes(None, None, None, configured, registered),
            vec!["default", "nerv", "flexoki", "gruvbox"]
        );
    }

    #[test]
    fn a_registered_theme_already_configured_is_not_cycled_twice() {
        // Registering a theme that shadows a builtin already in widget_themes
        // must not make Shift+T stop on it twice.
        assert_eq!(
            resolve_widget_themes(
                None,
                None,
                None,
                vec!["default".to_string(), "NERV".to_string()],
                vec!["nerv".to_string(), "flexoki".to_string()],
            ),
            vec!["default", "NERV", "flexoki"]
        );
    }

    #[test]
    fn a_registered_theme_can_be_the_requested_one() {
        // theme.toml alone is enough to reach a theme: no widget_themes entry.
        assert_eq!(
            resolve_widget_themes(
                Some("flexoki"),
                None,
                None,
                vec!["default".to_string()],
                vec!["flexoki".to_string()],
            ),
            vec!["flexoki", "default"]
        );
    }

    #[test]
    fn an_empty_registry_leaves_the_configured_cycle_untouched() {
        let configured = vec!["default".to_string(), "evangelion".to_string()];

        assert_eq!(
            resolve_widget_themes(None, None, None, configured.clone(), Vec::new()),
            configured
        );
    }
}
