use std::sync::atomic::{AtomicU64, Ordering};

use super::mode_builder::{configured_timer_durations, default_timer_config_durations};
use super::parsing::{parse_datetime, parse_duration, parse_size, parse_timezone};
use super::*;
use crate::config::TimerConfig;
use crate::config::{ClockWidgetConfig, ClockWidgetPopupActionConfig, WidgetPosition};
use clap::Parser;
use ratatui::{buffer::Buffer, layout::Rect};

/// An `App` already in clock mode with `clock` installed, which is the state
/// `init_app` leaves behind and the only one the key handlers care about.
fn app_in_clock_mode(clock: Clock, theme_state_path: Option<PathBuf>) -> App {
    App {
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
        theme_state_path,
        clock: Some(clock),
        timer: None,
        stopwatch: None,
        countdown: None,
        help_visible: false,
        help_scroll: 0,
    }
}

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
    let mut app = app_in_clock_mode(clock, Some(state_path.clone()));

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
    let mut app = app_in_clock_mode(clock, None);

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
    let mut app = app_in_clock_mode(clock, None);

    assert!(app.open_widget_popup_action(KeyCode::Char('x')));
    assert!(app.has_widget_popup_open());
    app.on_widget_popup_key(KeyCode::Esc);
    assert!(!app.has_widget_popup_open());
    assert!(!app.open_widget_popup_action(KeyCode::F(1)));
}

#[test]
fn help_panel_toggles_and_scrolls_modally() {
    let mut app = app_in_clock_mode(
        Clock::new(1, Style::default(), true, false, true, None, vec![], vec![]),
        None,
    );

    assert!(!app.has_help_open());
    app.toggle_help();
    assert!(app.has_help_open());

    app.on_help_key(KeyCode::PageDown);
    app.on_help_key(KeyCode::Home);
    app.on_help_key(KeyCode::Down);
    assert!(app.help_scroll > 0);

    app.on_help_key(KeyCode::Esc);
    assert!(!app.has_help_open());
    assert_eq!(app.help_scroll, 0);
}

fn builtin_theme_names() -> Vec<String> {
    vec![
        "default".to_string(),
        "evangelion".to_string(),
        "nerv".to_string(),
    ]
}

#[test]
fn configured_order_is_kept_when_nothing_requests_a_theme() {
    assert_eq!(
        resolve_widget_themes(None, None, None, builtin_theme_names(), Vec::new()),
        vec!["default", "evangelion", "nerv"]
    );
}

#[test]
fn a_requested_theme_moves_to_the_front_of_the_cycle() {
    let env = resolve_widget_themes(None, Some("nerv"), None, builtin_theme_names(), Vec::new());
    let persisted =
        resolve_widget_themes(None, None, Some("nerv"), builtin_theme_names(), Vec::new());

    assert_eq!(env, vec!["nerv", "default", "evangelion"]);
    assert_eq!(persisted, env, "env and persisted rotate the same way");
    assert_eq!(
        resolve_widget_themes(
            None,
            None,
            Some("evangelion"),
            builtin_theme_names(),
            Vec::new()
        ),
        vec!["evangelion", "nerv", "default"]
    );
}

#[test]
fn the_environment_outranks_the_persisted_selection() {
    assert_eq!(
        resolve_widget_themes(
            None,
            Some("evangelion"),
            Some("nerv"),
            builtin_theme_names(),
            Vec::new(),
        ),
        vec!["evangelion", "default", "nerv"]
    );
    assert_eq!(
        resolve_widget_themes(
            Some("default"),
            Some("nerv"),
            None,
            builtin_theme_names(),
            Vec::new()
        ),
        vec!["default", "evangelion", "nerv"]
    );
}

#[test]
fn an_unknown_requested_theme_is_ignored_or_prepended() {
    // A persisted name that is no longer configured is dropped: it would be a
    // ghost entry in the cycle for a theme the user deleted.
    assert_eq!(
        resolve_widget_themes(
            None,
            None,
            Some("missing"),
            builtin_theme_names(),
            Vec::new()
        ),
        vec!["default", "evangelion", "nerv"]
    );
    // An explicit --theme is honoured even when unconfigured: the user asked
    // for it on this run.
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
