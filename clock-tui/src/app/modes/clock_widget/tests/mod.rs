mod groups;
mod popup;

use ratatui::style::{Color, Style};
use ratatui::text::Line;

use super::ansi::widget_text;
use super::layout::widget_text_height;
use super::popup::{popup_title, top_right_popup_area};
use super::*;

#[test]
fn visible_widgets_never_exceed_configured_count() {
    let area = Rect::new(0, 0, 240, 50);
    assert_eq!(visible_widget_count(area, 0), 0);
    assert_eq!(visible_widget_count(area, 3), 3);
    assert_eq!(visible_widget_count(area, 10), 6);
}

#[test]
fn empty_title_suppresses_title_line() {
    let untitled = widget_text("", "hello\nworld", default_clock_theme());
    assert_eq!(untitled.lines.len(), 2);

    let titled = widget_text("Health", "hello\nworld", default_clock_theme());
    assert_eq!(titled.lines.len(), 3);

    assert_eq!(widget_text_height("", "one\ntwo", 80), 2);
}

#[test]
fn widget_title_distinguishes_empty_omitted_and_missing() {
    let widgets = ClockWidgets::new(
        vec![
            ClockWidgetConfig {
                title: Some(String::new()),
                command: vec!["self-header".to_string()],
                popup_actions: Vec::new(),
                refresh_secs: DEFAULT_WIDGET_REFRESH_SECS,
                timeout_secs: DEFAULT_WIDGET_TIMEOUT_SECS,
                position: WidgetPosition::Auto,
                group: None,
            },
            ClockWidgetConfig {
                title: None,
                command: vec!["fallback-command".to_string()],
                popup_actions: Vec::new(),
                refresh_secs: DEFAULT_WIDGET_REFRESH_SECS,
                timeout_secs: DEFAULT_WIDGET_TIMEOUT_SECS,
                position: WidgetPosition::Auto,
                group: None,
            },
            ClockWidgetConfig {
                title: None,
                command: Vec::new(),
                popup_actions: Vec::new(),
                refresh_secs: DEFAULT_WIDGET_REFRESH_SECS,
                timeout_secs: DEFAULT_WIDGET_TIMEOUT_SECS,
                position: WidgetPosition::Auto,
                group: None,
            },
        ],
        default_themes(),
    );

    assert_eq!(widgets.widgets[0].title(), "");
    assert_eq!(widgets.widgets[1].title(), "fallback-command");
    assert_eq!(widgets.widgets[2].title(), "widget");
}

#[test]
fn bottom_widget_renders_full_width_under_the_row() {
    let mut widgets = ClockWidgets::new(
        vec![
            widget_config("one"),
            widget_config("two"),
            bottom_widget_config("health"),
        ],
        default_themes(),
    );
    widgets.widgets[2].output = numbered_lines(4);
    let area = Rect::new(0, 2, 80, 38);
    let terminal_area = Rect::new(0, 0, 80, 40);
    let mut buffer = Buffer::empty(terminal_area);

    widgets.render(area, terminal_area, &mut buffer, default_clock_theme());

    // row widgets side by side on top
    assert!(widgets.widgets[0].visible);
    assert!(widgets.widgets[1].visible);
    assert_eq!(widgets.viewports[0].y, widgets.viewports[1].y);
    assert!(widgets.viewports[1].x > widgets.viewports[0].x);

    // bottom widget: full band width, below the row, sized to content
    assert!(widgets.widgets[2].visible);
    let bottom = widgets.viewports[2];
    assert!(bottom.y > widgets.viewports[0].y);
    // band width minus padding
    assert_eq!(bottom.width, area.width - 2);
    // title + 4 output lines
    assert_eq!(bottom.height, 5);
    // band ends at the bottom edge of the widget area
    assert_eq!(bottom.y + bottom.height + 1, area.y + area.height);
}

#[test]
fn bottom_widgets_do_not_count_against_row_widget_limit() {
    let mut configs = (0..ULTRAWIDE_TERMINAL_WIDGETS)
        .map(|index| widget_config(&format!("row-{index}")))
        .collect::<Vec<_>>();
    configs.push(bottom_widget_config("health"));
    let mut widgets = ClockWidgets::new(configs, default_themes());
    widgets.widgets[ULTRAWIDE_TERMINAL_WIDGETS].output = "ok".to_string();
    let area = Rect::new(0, 0, 240, 50);
    let mut buffer = Buffer::empty(area);

    widgets.render(area, area, &mut buffer, default_clock_theme());

    assert_eq!(widgets.widgets.len(), ULTRAWIDE_TERMINAL_WIDGETS + 1);
    assert!(widgets
        .widgets
        .iter()
        .take(ULTRAWIDE_TERMINAL_WIDGETS)
        .all(|widget| widget.visible));
    assert!(widgets.widgets[ULTRAWIDE_TERMINAL_WIDGETS].visible);
    assert!(widgets.viewports[ULTRAWIDE_TERMINAL_WIDGETS].y > widgets.viewports[0].y);
}

#[test]
fn bottom_widget_alone_takes_band_without_row() {
    let mut widgets = ClockWidgets::new(vec![bottom_widget_config("health")], default_themes());
    widgets.widgets[0].output = numbered_lines(3);
    let area = Rect::new(0, 0, 60, 30);
    let mut buffer = Buffer::empty(Rect::new(0, 0, 60, 30));

    widgets.render(area, area, &mut buffer, default_clock_theme());

    assert!(widgets.widgets[0].visible);
    let viewport = widgets.viewports[0];
    assert_eq!(viewport.height, 4); // title + 3 lines
    assert_eq!(viewport.y + viewport.height + 1, area.height);
}

#[test]
fn bottom_widget_is_capped_by_min_row_height() {
    let mut widgets = ClockWidgets::new(
        vec![widget_config("one"), bottom_widget_config("health")],
        default_themes(),
    );
    widgets.widgets[1].output = numbered_lines(100);
    let area = Rect::new(0, 0, 80, 20);
    let mut buffer = Buffer::empty(Rect::new(0, 0, 80, 20));

    widgets.render(area, area, &mut buffer, default_clock_theme());

    // the row keeps its minimum height even with oversized bottom output
    assert!(widgets.viewports[0].height >= MIN_WIDGET_ROW_HEIGHT - 2);
    let bottom = widgets.viewports[1];
    assert!(bottom.height <= area.height - MIN_WIDGET_ROW_HEIGHT);
    assert!(widgets.widgets[1].visible);
}

#[test]
fn hidden_bottom_widget_does_not_run_or_hit_test() {
    let mut widgets = ClockWidgets::new(
        vec![widget_config("one"), bottom_widget_config("health")],
        default_themes(),
    );
    widgets.widgets[1].output = numbered_lines(5);
    // area too small to grant the bottom widget its minimum height
    let area = Rect::new(0, 0, 40, 9);
    let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 9));

    widgets.render(area, area, &mut buffer, default_clock_theme());

    assert!(!widgets.widgets[1].visible);
    assert_eq!(widgets.viewports[1], Rect::default());
    assert_eq!(widgets.hit_test(5, 5), Some(0));
}

#[test]
fn widget_hit_testing_uses_last_rendered_viewports() {
    let mut widgets = ClockWidgets::new(
        vec![widget_config("one"), widget_config("two")],
        default_themes(),
    );
    let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 10));

    widgets.render(
        Rect::new(0, 2, 40, 8),
        Rect::new(0, 0, 40, 10),
        &mut buffer,
        default_clock_theme(),
    );

    assert_eq!(widgets.viewports.len(), 2);
    let first = widgets.viewports[0];
    let second = widgets.viewports[1];
    assert_eq!(widgets.hit_test(first.x, first.y), Some(0));
    assert_eq!(widgets.hit_test(second.x, second.y), Some(1));
    assert_eq!(widgets.hit_test(first.x + first.width, first.y), None);
    assert_eq!(widgets.hit_test(0, 0), None);
}

#[test]
fn widget_scroll_clamps_and_home_end_target_active_widget() {
    let mut widgets = ClockWidgets::new(
        vec![widget_config("one"), widget_config("two")],
        default_themes(),
    );
    widgets.widgets[0].output = numbered_lines(20);
    widgets.widgets[1].output = numbered_lines(20);
    let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 8));
    widgets.render(
        Rect::new(0, 0, 40, 8),
        Rect::new(0, 0, 40, 8),
        &mut buffer,
        default_clock_theme(),
    );

    widgets.scroll_at(1, 1, 50);
    widgets.render(
        Rect::new(0, 0, 40, 8),
        Rect::new(0, 0, 40, 8),
        &mut buffer,
        default_clock_theme(),
    );
    assert_eq!(widgets.active_widget, Some(0));
    assert_eq!(
        widgets.widgets[0].scroll,
        widgets.widgets[0].max_scroll(widgets.viewports[0])
    );
    assert_eq!(widgets.widgets[1].scroll, 0);

    widgets.scroll_active_to_top();
    assert_eq!(widgets.widgets[0].scroll, 0);
    widgets.scroll_active_to_bottom();
    assert_eq!(
        widgets.widgets[0].scroll,
        widgets.widgets[0].max_scroll(widgets.viewports[0])
    );
}

#[test]
fn hiding_all_widgets_stops_refreshes_and_preserves_layout_state() {
    let mut weather = grouped_widget_config("weather", Some("weather"));
    weather.popup_actions = vec![popup_action_config('d', &["details"])];
    let mut widgets = ClockWidgets::new(
        vec![weather, grouped_widget_config("github", Some("github"))],
        default_themes(),
    );
    let area = Rect::new(0, 0, 80, 20);
    let mut buffer = Buffer::empty(area);
    widgets.render(area, area, &mut buffer, default_clock_theme());
    widgets.widgets[0].output = "22C sunny".to_string();

    widgets.hide_all();
    widgets.tick();

    assert!(widgets.widgets.iter().all(|widget| !widget.visible));
    assert!(widgets.widgets.iter().all(|widget| !widget.running));
    assert!(widgets
        .viewports
        .iter()
        .all(|area| *area == Rect::default()));
    assert_eq!(widgets.active_widget, None);
    assert!(!widgets.open_popup_action('d'));
    assert_eq!(widgets.current_group_for_test(), Some("weather"));
    assert_eq!(widgets.widgets[0].output, "22C sunny");

    widgets.render(area, area, &mut buffer, default_clock_theme());
    assert!(widgets.widgets[0].visible);
    assert!(!widgets.widgets[1].visible);
    assert_eq!(widgets.widgets[0].output, "22C sunny");
}

fn widget_config(title: &str) -> ClockWidgetConfig {
    ClockWidgetConfig {
        title: Some(title.to_string()),
        command: vec![title.to_string()],
        popup_actions: Vec::new(),
        refresh_secs: DEFAULT_WIDGET_REFRESH_SECS,
        timeout_secs: DEFAULT_WIDGET_TIMEOUT_SECS,
        position: WidgetPosition::Auto,
        group: None,
    }
}

fn popup_action_config(key: char, args: &[&str]) -> ClockWidgetPopupActionConfig {
    ClockWidgetPopupActionConfig {
        key,
        label: Some("details".to_string()),
        title: None,
        command: Vec::new(),
        args: args.iter().map(|arg| (*arg).to_string()).collect(),
        timeout_secs: None,
    }
}

fn grouped_widget_config(title: &str, group: Option<&str>) -> ClockWidgetConfig {
    ClockWidgetConfig {
        group: group.map(str::to_string),
        ..widget_config(title)
    }
}

fn default_themes() -> Vec<String> {
    vec![
        "default".to_string(),
        "evangelion".to_string(),
        "nerv".to_string(),
    ]
}

fn default_clock_theme() -> ClockTheme {
    ClockTheme::named("default", Style::default())
}

fn bottom_widget_config(title: &str) -> ClockWidgetConfig {
    ClockWidgetConfig {
        position: WidgetPosition::Bottom,
        ..widget_config(title)
    }
}

fn numbered_lines(count: usize) -> String {
    (0..count)
        .map(|index| format!("line {index}"))
        .collect::<Vec<_>>()
        .join("\n")
}
