use super::*;

#[test]
fn groups_cycle_in_first_appearance_order() {
    let mut widgets = ClockWidgets::new(
        vec![
            grouped_widget_config("weather", Some("weather")),
            grouped_widget_config("github", Some("github")),
            grouped_widget_config("forecast", Some("weather")),
        ],
        default_themes(),
    );

    // First group in config order is the one shown at startup.
    assert_eq!(widgets.current_group_for_test(), Some("weather"));

    widgets.cycle_group();
    assert_eq!(widgets.current_group_for_test(), Some("github"));

    // Only two distinct groups, so it wraps back rather than visiting
    // "weather" twice for the two weather widgets.
    widgets.cycle_group();
    assert_eq!(widgets.current_group_for_test(), Some("weather"));
}

#[test]
fn render_shows_active_group_and_always_shows_ungrouped() {
    let mut widgets = ClockWidgets::new(
        vec![
            grouped_widget_config("weather", Some("weather")),
            grouped_widget_config("github", Some("github")),
            grouped_widget_config("calendar", None),
        ],
        default_themes(),
    );
    let area = Rect::new(0, 0, 80, 30);
    let mut buffer = Buffer::empty(area);

    widgets.render(area, area, &mut buffer, default_clock_theme());
    assert!(widgets.widgets[0].visible, "active group is rendered");
    assert!(!widgets.widgets[1].visible, "inactive group is hidden");
    assert!(widgets.widgets[2].visible, "ungrouped is always rendered");

    widgets.cycle_group();
    widgets.render(area, area, &mut buffer, default_clock_theme());
    assert!(!widgets.widgets[0].visible);
    assert!(widgets.widgets[1].visible);
    assert!(widgets.widgets[2].visible);
}

#[test]
fn hidden_group_keeps_its_output_across_a_cycle() {
    let mut widgets = ClockWidgets::new(
        vec![
            grouped_widget_config("weather", Some("weather")),
            grouped_widget_config("github", Some("github")),
        ],
        default_themes(),
    );
    widgets.widgets[0].output = "22C sunny".to_string();

    widgets.cycle_group();
    widgets.cycle_group();

    // Unlike a theme cycle, switching groups must not reset output to
    // "Loading..." — returning to a group should be instant.
    assert_eq!(widgets.widgets[0].output, "22C sunny");
}

#[test]
fn cycling_group_before_render_does_not_refresh_previous_group() {
    let mut widgets = ClockWidgets::new(
        vec![
            grouped_widget_config("weather", Some("weather")),
            grouped_widget_config("github", Some("github")),
        ],
        default_themes(),
    );

    widgets.widgets[0].visible = true;
    assert_eq!(widgets.current_group_for_test(), Some("weather"));

    widgets.cycle_group();
    widgets.tick();

    assert_eq!(widgets.current_group_for_test(), Some("github"));
    assert!(!widgets.widgets[0].running);
    assert!(!widgets.widgets[1].running);
}

#[test]
fn cycling_is_inert_without_at_least_two_groups() {
    let mut widgets = ClockWidgets::new(
        vec![widget_config("a"), widget_config("b")],
        default_themes(),
    );
    let area = Rect::new(0, 0, 80, 30);
    let mut buffer = Buffer::empty(area);

    widgets.cycle_group();

    assert_eq!(widgets.current_group_for_test(), None);
    widgets.render(area, area, &mut buffer, default_clock_theme());
    assert!(widgets.widgets.iter().all(|widget| widget.visible));
}

#[test]
fn blank_group_is_treated_as_ungrouped() {
    let widgets = ClockWidgets::new(
        vec![
            grouped_widget_config("spaces", Some("   ")),
            grouped_widget_config("real", Some("  github  ")),
        ],
        default_themes(),
    );

    assert_eq!(widgets.widgets[0].group, None);
    assert_eq!(widgets.widgets[1].group.as_deref(), Some("github"));
    assert_eq!(widgets.groups, vec!["github".to_string()]);
}
