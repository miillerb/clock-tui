//! Turning a config file plus command-line flags into a ready mode.
//!
//! A flag turns its feature on; the config key is the default when the flag is
//! absent. So every field reads , never the flag alone,
//! which would make a  in config.toml unreachable.

use chrono::{Duration, Local};
use chrono_tz::Tz;
use ratatui::style::Style;

use crate::config::{Config, TimerConfig};

use super::modes::{Countdown, DurationFormat, Timer};
use super::parsing::{parse_datetime, parse_duration};
use super::{Mode, DEFAULT_TIMER_BREAK_MINUTES, DEFAULT_TIMER_WORK_MINUTES};

pub(super) fn default_timer_config_durations() -> Vec<Duration> {
    vec![
        Duration::minutes(DEFAULT_TIMER_WORK_MINUTES),
        Duration::minutes(DEFAULT_TIMER_BREAK_MINUTES),
    ]
}

pub(super) fn configured_timer_durations(config: &TimerConfig) -> Vec<Duration> {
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
pub(super) struct ClockFlags {
    pub(super) no_date: bool,
    pub(super) no_seconds: bool,
    pub(super) millis: bool,
    pub(super) timezone: Option<Tz>,
}

/// The mode named by `[default] mode`, with that mode's own config section
/// supplying its starting values.
pub(super) fn mode_from_config(name: &str, config: Option<&Config>) -> Mode {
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
pub(super) fn build_timer(config: Option<&Config>, size: u16, style: Style, mode: Mode) -> Timer {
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

pub(super) fn build_countdown(
    config: Option<&Config>,
    size: u16,
    style: Style,
    mode: Mode,
) -> Countdown {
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
