use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

fn temporary_state_path() -> PathBuf {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir()
        .join(format!(
            "clock-tui-state-test-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ))
        .join(STATE_FILE_NAME)
}

#[test]
fn clock_widget_defaults_and_string_command_parse() {
    let config: Config = toml::from_str(
        r#"
        [clock]
        [[clock.widgets]]
        title = "Pending"
        command = "ghpending"
        "#,
    )
    .unwrap();

    let widget = &config.clock.widgets[0];
    assert_eq!(widget.title.as_deref(), Some("Pending"));
    assert_eq!(widget.command, vec!["ghpending"]);
    assert!(widget.popup_actions.is_empty());
    assert_eq!(widget.refresh_secs, 15 * 60);
    assert_eq!(widget.timeout_secs, 30);
    assert_eq!(widget.position, WidgetPosition::Auto);
}

#[test]
fn clock_widget_bottom_position_parse() {
    let config: Config = toml::from_str(
        r#"
        [clock]
        [[clock.widgets]]
        command = "system-health"
        position = "bottom"
        "#,
    )
    .unwrap();

    assert_eq!(config.clock.widgets[0].position, WidgetPosition::Bottom);
}

#[test]
fn clock_widget_themes_default_and_parse() {
    let default_config: Config = toml::from_str("[clock]").unwrap();
    assert_eq!(
        default_config.clock.widget_themes,
        vec!["default", "evangelion", "nerv"]
    );

    let custom_config: Config = toml::from_str(
        r#"
        [clock]
        widget_themes = ["light", "dark"]
        "#,
    )
    .unwrap();
    assert_eq!(custom_config.clock.widget_themes, vec!["light", "dark"]);
}

#[test]
fn clock_widget_arg_command_parse() {
    let config: Config = toml::from_str(
        r#"
        [clock]
        [[clock.widgets]]
        command = ["sh", "-c", "printf ok"]
        refresh_secs = 5
        timeout_secs = 2

        [[clock.widgets.popup_actions]]
        key = "d"
        label = "details"
        args = ["--details"]
        timeout_secs = 4
        "#,
    )
    .unwrap();

    let widget = &config.clock.widgets[0];
    assert_eq!(widget.command, vec!["sh", "-c", "printf ok"]);
    assert_eq!(widget.refresh_secs, 5);
    assert_eq!(widget.timeout_secs, 2);
    assert_eq!(widget.popup_actions.len(), 1);
    let action = &widget.popup_actions[0];
    assert_eq!(action.key, 'd');
    assert_eq!(action.label.as_deref(), Some("details"));
    assert_eq!(action.args, vec!["--details"]);
    assert_eq!(action.timeout_secs, Some(4));
}

#[test]
fn config_paths_prefer_absolute_xdg_and_remove_duplicates() {
    let root = std::env::current_dir().unwrap();
    let xdg = root.join("xdg");
    let home = root.join("home");
    let paths = tclock_paths_from_dirs(
        Some(xdg.clone()),
        Some(home.clone()),
        Some(xdg.clone()),
        CONFIG_FILE_NAME,
    );

    assert_eq!(
        paths,
        vec![
            xdg.join("tclock").join("config.toml"),
            home.join(".config").join("tclock").join("config.toml"),
        ]
    );
}

#[test]
fn config_paths_ignore_relative_xdg_config_home() {
    let root = std::env::current_dir().unwrap();
    let home = root.join("home");
    let native = root.join("native");
    let paths = tclock_paths_from_dirs(
        Some(PathBuf::from("relative")),
        Some(home.clone()),
        Some(native.clone()),
        CONFIG_FILE_NAME,
    );

    assert_eq!(
        paths,
        vec![
            home.join(".config").join("tclock").join("config.toml"),
            native.join("tclock").join("config.toml"),
        ]
    );
}

#[test]
fn selected_theme_state_round_trips_separately_from_config() {
    let state_path = temporary_state_path();

    Config::save_selected_theme(&state_path, "flexoki").unwrap();

    assert_eq!(
        Config::load_selected_theme(&state_path).as_deref(),
        Some("flexoki")
    );
    assert!(!state_path.with_file_name(CONFIG_FILE_NAME).exists());

    std::fs::remove_dir_all(state_path.parent().unwrap()).unwrap();
}

mod theme_file_tests {
    use super::*;

    #[test]
    fn theme_paths_mirror_config_paths_with_a_different_file_name() {
        let root = std::env::current_dir().unwrap();
        let xdg = root.join("xdg");
        let home = root.join("home");

        let config_paths = tclock_paths_from_dirs(
            Some(xdg.clone()),
            Some(home.clone()),
            None,
            CONFIG_FILE_NAME,
        );
        let theme_paths =
            tclock_paths_from_dirs(Some(xdg.clone()), Some(home.clone()), None, THEME_FILE_NAME);

        // Same directories, same order, same dedup: only the file name differs.
        assert_eq!(config_paths.len(), theme_paths.len());
        for (config, theme) in config_paths.iter().zip(&theme_paths) {
            assert_eq!(config.parent(), theme.parent());
            assert_eq!(config.file_name().unwrap(), "config.toml");
            assert_eq!(theme.file_name().unwrap(), "theme.toml");
        }
    }

    #[test]
    fn theme_spec_defaults_bold_title_and_marker_but_not_clock() {
        let file: ThemeFile = toml::from_str(
            r##"
            [themes.minimal]
            clock = "#4385BE"
            "##,
        )
        .unwrap();

        let spec = &file.themes["minimal"];
        assert!(spec.bold_title);
        assert!(spec.bold_marker);
        assert!(!spec.bold_clock);
        assert_eq!(spec.text, None);
    }

    #[test]
    fn unknown_theme_fields_are_rejected() {
        // deny_unknown_fields turns a typo into an error instead of a role that
        // silently never applies.
        let result: Result<ThemeFile, _> = toml::from_str(
            r##"
            [themes.typo]
            clocks = "#4385BE"
            "##,
        );

        assert!(result.is_err());
    }

    #[test]
    fn an_empty_theme_file_parses_to_an_empty_registry() {
        let file: ThemeFile = toml::from_str("").unwrap();
        assert!(file.themes.is_empty());
    }
}
