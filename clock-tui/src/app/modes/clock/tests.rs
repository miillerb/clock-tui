use super::*;
use ratatui::style::Color;

#[test]
fn widgets_get_extra_height_when_width_limits_square_clock() {
    let layout = clock_widgets_layout(Rect::new(0, 0, 80, 80), 8, 1);

    assert_eq!(layout.clock_size, 1);
    assert_eq!(layout.clock_area.height, 9);
    assert_eq!(layout.widgets_area.height, 71);
}

#[test]
fn wide_clock_height_is_capped_to_top_half() {
    let layout = clock_widgets_layout(Rect::new(0, 0, 500, 50), 8, 1);

    assert_eq!(layout.clock_size, 4);
    assert!(layout.clock_area.height <= 25);
    assert_eq!(layout.clock_area.height, 24);
    assert_eq!(layout.widgets_area.height, 26);
}

#[test]
fn clock_layout_leaves_vertical_breathing_without_header() {
    let layout = clock_widgets_layout(Rect::new(0, 0, 500, 50), 8, 0);

    assert_eq!(layout.clock_size, 4);
    assert_eq!(layout.clock_area.height, 22);
    assert_eq!(layout.widgets_area.height, 28);
}

#[test]
fn clock_layout_handles_tiny_areas() {
    let layout = clock_widgets_layout(Rect::new(0, 0, 10, 1), 8, 1);

    assert_eq!(layout.clock_area.height, 1);
    assert_eq!(layout.widgets_area.height, 0);
}

#[test]
fn two_line_header_reserves_two_extra_rows() {
    // Two rows, not one: render_centered splits the block's padding evenly
    // above and below the clock, so a single extra row buys nothing above.
    for size in 1..=4u16 {
        assert_eq!(
            clock_height_for_size(size, 2),
            clock_height_for_size(size, 1) + 2
        );
    }
}

#[test]
fn two_line_header_may_shrink_the_clock_within_a_fixed_budget() {
    let area = Rect::new(0, 0, 500, 50);
    let one = clock_widgets_layout(area, 8, 1);
    let two = clock_widgets_layout(area, 8, 2);

    // The extra header row comes out of the clock's own vertical budget, so
    // the glyphs shrink rather than the widget area below losing height.
    assert!(two.clock_size < one.clock_size);
    assert!(two.widgets_area.height >= one.widgets_area.height);
}

// Regression: the two-line header rendered nothing at all. The extra row
// went into the block height, centering pushed half of it below the clock,
// and render_centered's clearance check then refused to draw the header.
#[test]
fn two_line_header_leaves_room_above_the_clock() {
    for header_lines in 1..=2u16 {
        let clock_height = clock_height_for_size(1, header_lines);
        let glyph_rows = 5;
        let rows_above = (clock_height - glyph_rows) / 2;

        assert!(
            rows_above > header_lines,
            "{header_lines} linha(s) de cabecalho precisam de {} linhas livres, sobraram {rows_above}",
            header_lines + 1
        );
    }
}

#[test]
fn clock_header_uses_friendly_date_format() {
    let now = NaiveDateTime::parse_from_str("2026-06-07 01:41:24", "%Y-%m-%d %H:%M:%S").unwrap();

    assert_eq!(
        format_clock_header(now, None),
        "Domingo, 7 de junho de 2026"
    );
}

#[test]
fn clock_header_puts_timezone_on_its_own_line() {
    let now = NaiveDateTime::parse_from_str("2026-06-07 01:41:24", "%Y-%m-%d %H:%M:%S").unwrap();

    let header = format_clock_header(now, Some(chrono_tz::America::Belem));

    assert_eq!(header, "Domingo, 7 de junho de 2026\nAmerica/Belem");
    assert_eq!(header.lines().count(), 2);
}

#[test]
fn clock_header_covers_every_weekday() {
    // 2026-06-01 is a Monday, so seven consecutive days walk the whole table
    // and would catch an off-by-one in num_days_from_monday.
    let expected = [
        "Segunda-feira",
        "Terça-feira",
        "Quarta-feira",
        "Quinta-feira",
        "Sexta-feira",
        "Sábado",
        "Domingo",
    ];

    for (offset, name) in expected.iter().enumerate() {
        let day = 1 + offset;
        let now = NaiveDateTime::parse_from_str(
            &format!("2026-06-{day:02} 12:00:00"),
            "%Y-%m-%d %H:%M:%S",
        )
        .unwrap();

        assert_eq!(
            format_clock_header(now, None),
            format!("{name}, {day} de junho de 2026")
        );
    }
}

#[test]
fn clock_header_covers_every_month() {
    let expected = [
        "janeiro",
        "fevereiro",
        "março",
        "abril",
        "maio",
        "junho",
        "julho",
        "agosto",
        "setembro",
        "outubro",
        "novembro",
        "dezembro",
    ];

    for (index, name) in expected.iter().enumerate() {
        let month = index + 1;
        let now = NaiveDateTime::parse_from_str(
            &format!("2026-{month:02}-15 12:00:00"),
            "%Y-%m-%d %H:%M:%S",
        )
        .unwrap();

        assert!(
            format_clock_header(now, None).contains(&format!(" de {name} de 2026")),
            "mes {month} deveria render {name}"
        );
    }
}

#[test]
fn capitalize_first_raises_only_the_leading_char() {
    assert_eq!(capitalize_first("terça-feira"), "Terça-feira");
    assert_eq!(capitalize_first("sábado"), "Sábado");
    assert_eq!(capitalize_first(""), "");
}

#[test]
fn clock_theme_cycle_updates_clock_palette() {
    let mut clock = Clock::new(
        1,
        Style::default().fg(Color::Green),
        true,
        false,
        true,
        None,
        Vec::new(),
        vec!["nerv".to_string(), "default".to_string()],
    );

    assert_eq!(clock.current_widget_theme_for_test(), "nerv");
    assert_eq!(
        clock.current_theme_for_test().clock_style.fg,
        Some(Color::Indexed(196))
    );
    assert_eq!(
        clock.current_theme_for_test().text_style.fg,
        Some(Color::Indexed(214))
    );

    assert_eq!(clock.cycle_widget_theme().as_deref(), Some("default"));

    assert_eq!(clock.current_widget_theme_for_test(), "default");
    assert_eq!(
        clock.current_theme_for_test().clock_style.fg,
        Some(Color::Green)
    );
}

#[test]
fn theme_popup_renders_without_configured_widgets() {
    let mut clock = Clock::new(
        1,
        Style::default().fg(Color::Green),
        false,
        false,
        true,
        None,
        Vec::new(),
        vec!["nerv".to_string(), "default".to_string()],
    );
    let area = Rect::new(0, 0, 80, 24);
    let mut buffer = Buffer::empty(area);

    assert_eq!(clock.cycle_widget_theme().as_deref(), Some("default"));
    clock.render(area, &mut buffer);

    let rendered = (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(rendered.contains("Tema: default"));
}

#[test]
fn format_time_includes_seconds_only_when_requested() {
    let now = NaiveDateTime::parse_from_str("2026-06-07 01:41:24", "%Y-%m-%d %H:%M:%S").unwrap();

    assert_eq!(format_time(now, false, false), "01:41");
    assert_eq!(format_time(now, false, true), "01:41:24");
}

#[test]
fn text_fits_respects_character_spacing() {
    // HH:MM:SS => 8 glyphs * 6 cols + 7 spaces * 2 = 62 cols.
    assert!(text_fits("01:41:24", 1, 62));
    assert!(!text_fits("01:41:24", 1, 61));

    // HH:MM => 5 glyphs * 6 cols + 4 spaces * 2 = 38 cols.
    assert!(text_fits("01:41", 1, 38));
    assert!(!text_fits("01:41", 1, 37));

    // Larger fonts need more space.
    assert!(!text_fits("01:41:24", 2, 62));
    assert!(text_fits("01:41:24", 2, 124));
}

#[test]
fn narrow_area_drops_seconds_instead_of_leaving_dangling_colon() {
    let mut clock = Clock::new(
        1,
        Style::default().fg(Color::Green),
        false,
        false,
        true,
        None,
        Vec::new(),
        vec!["default".to_string()],
    );
    // Wide enough for HH:MM (38 cols), too narrow for HH:MM:SS (62 cols).
    let area = Rect::new(0, 0, 47, 10);
    let mut buffer = Buffer::empty(area);

    clock.render(area, &mut buffer);

    // HH:MM fits and gets centered, so the leftmost rendered column is
    // shifted right. If seconds were kept, the text would be clipped
    // against the left edge and start at column 0.
    let leftmost = (0..area.height)
        .filter_map(|y| {
            (0..area.width)
                .find(|&x| buffer[(x, y)].symbol() != " ")
                .map(|x| (y, x))
        })
        .min_by_key(|&(_, x)| x);
    assert!(
        leftmost.map(|(_, x)| x).unwrap_or(0) > 0,
        "segundos deveriam ter sido omitidos em area estreita, deixando texto centralizado"
    );
}
