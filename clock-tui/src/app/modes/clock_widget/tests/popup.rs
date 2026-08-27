use super::*;

#[test]
fn visible_widget_popup_action_runs_and_closes() {
    let mut config = widget_config("health");
    config.command = vec!["printf".to_string()];
    config.popup_actions = vec![popup_action_config('d', &["failed unit: example.service"])];
    let mut widgets = ClockWidgets::new(vec![config], default_themes());
    let area = Rect::new(0, 0, 80, 24);
    let mut buffer = Buffer::empty(area);
    widgets.render(area, area, &mut buffer, default_clock_theme());

    assert!(widgets.open_popup_action('d'));
    assert!(widgets.has_popup_open());
    let deadline = Instant::now() + Duration::from_secs(2);
    while widgets
        .popup
        .as_ref()
        .is_some_and(|popup| popup.output == "Loading...")
        && Instant::now() < deadline
    {
        thread::sleep(Duration::from_millis(10));
        widgets.tick();
    }

    assert_eq!(
        widgets.popup.as_ref().map(|popup| popup.output.as_str()),
        Some("failed unit: example.service")
    );
    widgets.render_popup(area, &mut buffer, default_clock_theme());
    assert!(widgets.popup_viewport.width > 0);

    widgets.close_popup();
    assert!(!widgets.has_popup_open());
}

#[test]
fn active_widget_wins_when_popup_keys_overlap() {
    let mut first = widget_config("first");
    first.popup_actions = vec![popup_action_config('d', &["first"])];
    let mut second = widget_config("second");
    second.popup_actions = vec![popup_action_config('d', &["second"])];
    let mut widgets = ClockWidgets::new(vec![first, second], default_themes());
    let area = Rect::new(0, 0, 80, 20);
    let mut buffer = Buffer::empty(area);
    widgets.render(area, area, &mut buffer, default_clock_theme());

    widgets.scroll_at(60, 5, 0);
    assert!(widgets.open_popup_action('d'));

    assert_eq!(
        widgets.popup.as_ref().map(|popup| popup.widget_index),
        Some(1)
    );
}

#[test]
fn cycling_theme_renders_a_temporary_popup() {
    let mut widgets = ClockWidgets::new(Vec::new(), default_themes());
    let area = Rect::new(0, 0, 80, 24);
    let mut buffer = Buffer::empty(area);

    assert_eq!(widgets.cycle_theme().as_deref(), Some("evangelion"));
    widgets.render_theme_popup(area, &mut buffer, default_clock_theme());

    let popup = top_right_popup_area(area, "Tema: evangelion".len());
    let label = (popup.x + 1..popup.x + popup.width - 1)
        .map(|x| buffer[(x, popup.y + 1)].symbol())
        .collect::<String>();
    assert_eq!(label, "Tema: evangelion");
    assert_eq!(
        buffer[(popup.x, popup.y)].style().fg,
        default_clock_theme().widget_marker_style.fg
    );

    widgets.mark_theme_not_saved();
    let mut buffer = Buffer::empty(area);
    widgets.render_theme_popup(area, &mut buffer, default_clock_theme());
    let unsaved_label = "Tema: evangelion (não salvo)";
    let popup = top_right_popup_area(area, Line::from(unsaved_label).width());
    let label = (popup.x + 1..popup.x + popup.width - 1)
        .map(|x| buffer[(x, popup.y + 1)].symbol())
        .collect::<String>();
    assert_eq!(label, unsaved_label);

    widgets.theme_popup_started_at =
        Some(Instant::now().checked_sub(THEME_POPUP_DURATION).unwrap());
    widgets.render_theme_popup(area, &mut buffer, default_clock_theme());
    assert_eq!(widgets.theme_popup_started_at, None);
}

#[test]
fn cycling_theme_refreshes_visible_widgets_and_ignores_single_theme() {
    let mut widgets = ClockWidgets::new(
        vec![widget_config("one"), widget_config("hidden")],
        default_themes(),
    );
    let area = Rect::new(0, 0, 40, 8);
    let mut buffer = Buffer::empty(area);
    widgets.render(area, area, &mut buffer, default_clock_theme());
    widgets.widgets[0].output = "old".to_string();
    widgets.widgets[0].next_run = Instant::now() + Duration::from_secs(60);
    widgets.widgets[1].visible = false;
    widgets.widgets[1].output = "old hidden".to_string();
    widgets.widgets[1].next_run = Instant::now() + Duration::from_secs(60);

    assert_eq!(widgets.cycle_theme().as_deref(), Some("evangelion"));

    assert_eq!(widgets.current_theme(), "evangelion");
    assert_eq!(widgets.widgets[0].output, "Loading...");
    assert!(widgets.widgets[0].next_run <= Instant::now());
    assert_eq!(widgets.widgets[1].output, "old hidden");
    assert!(widgets.widgets[1].next_run <= Instant::now());

    let mut single = ClockWidgets::new(vec![widget_config("one")], vec!["only".to_string()]);
    single.render(area, area, &mut buffer, default_clock_theme());
    single.widgets[0].output = "old".to_string();
    assert_eq!(single.cycle_theme(), None);
    assert_eq!(single.current_theme(), "only");
    assert_eq!(single.widgets[0].output, "old");
    assert_eq!(single.theme_popup_started_at, None);
}

#[test]
fn popup_actions_are_generic_commands_with_widget_defaults() {
    let mut config = widget_config("health");
    config.command = vec!["printf".to_string()];
    config.timeout_secs = 7;
    config.popup_actions = vec![popup_action_config('d', &["failure details"])];

    let widgets = ClockWidgets::new(vec![config], default_themes());
    let action = &widgets.widgets[0].popup_actions[0];

    assert_eq!(action.key, 'd');
    assert_eq!(action.command, vec!["printf", "failure details"]);
    assert_eq!(action.timeout, Duration::from_secs(7));
    assert_eq!(popup_title(&widgets.widgets[0], action), "health · details");
}

#[test]
fn popup_action_can_replace_command_and_timeout() {
    let mut config = widget_config("health");
    config.popup_actions = vec![ClockWidgetPopupActionConfig {
        key: 'x',
        label: None,
        title: Some("Custom diagnostics".to_string()),
        command: vec!["printf".to_string(), "%s".to_string()],
        args: vec!["alternate".to_string()],
        timeout_secs: Some(3),
    }];

    let widgets = ClockWidgets::new(vec![config], default_themes());
    let action = &widgets.widgets[0].popup_actions[0];

    assert_eq!(action.command, vec!["printf", "%s", "alternate"]);
    assert_eq!(action.timeout, Duration::from_secs(3));
    assert_eq!(
        popup_title(&widgets.widgets[0], action),
        "Custom diagnostics"
    );
}

#[test]
fn widget_title_chrome_uses_clock_theme_styles() {
    let text = widget_text("Health", "ok", ClockTheme::named("nerv", Style::default()));

    assert_eq!(text.lines[0].spans[0].style.fg, Some(Color::Indexed(48)));
    assert_eq!(text.lines[0].spans[1].style.fg, Some(Color::Indexed(214)));
    assert_eq!(text.lines[1].spans[0].style.fg, Some(Color::Indexed(172)));
}
