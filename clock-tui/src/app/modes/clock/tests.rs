use super::*;
use ratatui::style::Color;

#[test]
fn widgets_get_extra_height_when_width_limits_square_clock() {
    let layout = clock_widgets_layout(Rect::new(0, 0, 80, 80), 8, 1);

    assert_eq!(layout.clock_size, 1);
    assert_eq!(layout.clock_area.height, 10);
    assert_eq!(layout.widgets_area.height, 70);
}

#[test]
fn wide_clock_height_is_capped_to_top_half() {
    let layout = clock_widgets_layout(Rect::new(0, 0, 500, 50), 8, 1);

    assert_eq!(layout.clock_size, 4);
    assert!(layout.clock_area.height <= 25);
    assert_eq!(layout.clock_area.height, 25);
    assert_eq!(layout.widgets_area.height, 25);
}

#[test]
fn clock_layout_leaves_vertical_breathing_without_header() {
    let layout = clock_widgets_layout(Rect::new(0, 0, 500, 50), 8, 0);

    assert_eq!(layout.clock_size, 4);
    assert_eq!(layout.clock_area.height, 23);
    assert_eq!(layout.widgets_area.height, 27);
}

#[test]
fn clock_layout_handles_tiny_areas() {
    let layout = clock_widgets_layout(Rect::new(0, 0, 10, 1), 8, 1);

    assert_eq!(layout.clock_area.height, 1);
    assert_eq!(layout.widgets_area.height, 0);
}

#[test]
fn each_extra_header_line_reserves_exactly_one_row() {
    // One row, not two. It used to be two because render_centered split the
    // block's padding evenly, so an odd row bought nothing above the digits.
    // It now places the header first and moves the digits down for it, and the
    // second row was pure gap between the clock and the widgets under it.
    for size in 1..=4u16 {
        assert_eq!(
            clock_height_for_size(size, 2),
            clock_height_for_size(size, 1) + 1
        );
    }
}

/// Two blank rows between the last digit and the first line of a widget, at
/// every terminal size and with either header shape. One of them is the clock
/// block's own bottom margin and the other is the widget area's top padding —
/// which is why the constant is 1 and the visible gap is 2.
#[test]
fn two_blank_rows_separate_the_clock_from_the_widgets() {
    fn gap(cols: u16, rows: u16, header_lines: u16) -> usize {
        let widget = |name: &str| ClockWidgetConfig {
            title: Some(name.to_string()),
            command: vec!["true".to_string()],
            popup_actions: Vec::new(),
            refresh_secs: crate::config::DEFAULT_WIDGET_REFRESH_SECS,
            timeout_secs: crate::config::DEFAULT_WIDGET_TIMEOUT_SECS,
            position: crate::config::WidgetPosition::Auto,
            group: None,
        };
        let timezone = (header_lines > 1).then_some(chrono_tz::America::Belem);
        let mut clock = Clock::new(
            1,
            Style::default().fg(Color::Green),
            true,
            false,
            true,
            timezone,
            vec![widget("a"), widget("b")],
            vec!["default".to_string()],
        );
        let area = Rect::new(0, 0, cols, rows);
        let mut buffer = Buffer::empty(area);
        clock.render(area, &mut buffer);

        let kinds: Vec<char> = (0..rows)
            .map(|y| {
                let row: String = (0..cols).map(|x| buffer[(x, y)].symbol()).collect();
                if row.contains('\u{2588}') {
                    'D'
                } else if row.trim().is_empty() {
                    '.'
                } else {
                    'T'
                }
            })
            .collect();
        let last_digit = kinds.iter().rposition(|&k| k == 'D').expect("sem digitos");
        kinds[last_digit + 1..]
            .iter()
            .take_while(|&&k| k == '.')
            .count()
    }

    for cols in [80u16, 120, 140, 200] {
        for rows in [18u16, 20, 24, 30, 40, 50] {
            for header_lines in 1..=2u16 {
                assert_eq!(
                    gap(cols, rows, header_lines),
                    2,
                    "{cols}x{rows} com {header_lines} linha(s) de cabecalho"
                );
            }
        }
    }

    // Under eighteen rows the layout caps the clock at the top half of the
    // terminal, and the block no longer fits: two header lines, the gap under
    // them, five rows of digits and a row below add up to more than the area.
    // The row below is what goes, because it is whitespace and the timezone is
    // not. Pinned so the trade is a decision on the record rather than
    // something a future reader discovers on a small terminal.
    for rows in 14..=17u16 {
        assert_eq!(gap(140, rows, 2), 1, "{rows} linhas");
    }
}

#[test]
fn an_extra_header_line_never_costs_the_widgets_height() {
    let area = Rect::new(0, 0, 500, 50);
    let one = clock_widgets_layout(area, 8, 1);
    let two = clock_widgets_layout(area, 8, 2);

    // Where the extra row comes from depends on the budget: at this one it
    // does not fit beside a size-4 clock, so the glyphs drop a size and the
    // widget band ends up with more room, not less. That direction is the
    // invariant — the widgets never pay for a line of the clock's own header.
    assert!(two.clock_size <= one.clock_size);
    assert!(two.widgets_area.height >= one.widgets_area.height);
}

// Regression: the two-line header rendered nothing at all. The extra row went
// into the block height, centering pushed half of it below the clock, and the
// clearance check then refused to draw the header. The block is now sized for
// what the layout actually places: a margin row, the header, the row under it,
// the digits, and one row below.
#[test]
fn the_reserved_block_holds_the_header_and_its_gap() {
    let glyph_rows = 5;
    for header_lines in 1..=2u16 {
        let needed = glyph_rows + header_lines + 2;
        assert!(
            clock_height_for_size(1, header_lines) >= needed,
            "{header_lines} linha(s) de cabecalho precisam de {needed} linhas no bloco"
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

/// A short terminal must not silently drop the date. Before this, the clock
/// stayed five rows tall at every height and the header fell off the top:
/// below eleven rows nothing above the digits was drawn at all.
#[test]
fn header_survives_a_short_area_and_drops_the_timezone_last() {
    let render_at = |height: u16| -> String {
        let mut clock = Clock::new(
            1,
            Style::default().fg(Color::Green),
            true,
            false,
            true,
            Some(chrono_tz::America::Belem),
            Vec::new(),
            vec!["default".to_string()],
        );
        let area = Rect::new(0, 0, 80, height);
        let mut buffer = Buffer::empty(area);
        clock.render(area, &mut buffer);
        (0..height)
            .map(|y| {
                (0..area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    // A header line costs its own row plus the blank one under it, so five and
    // six rows leave no room for one.
    assert!(!render_at(5).contains(" de "));
    assert!(!render_at(6).contains(" de "));

    // Two rows to spare buy the date and its gap; the timezone gives way.
    let tight = render_at(7);
    assert!(tight.contains(" de "), "a data deveria caber em 7 linhas");
    assert!(
        !tight.contains("America/Belem"),
        "o timezone deveria ser o primeiro a sair"
    );

    // From three rows up, both fit — and keep fitting as the area grows.
    for height in 8..=16 {
        let rendered = render_at(height);
        assert!(
            rendered.contains(" de ") && rendered.contains("America/Belem"),
            "altura {height} deveria mostrar data e timezone"
        );
    }
}

/// The layout gives up margins before it gives up content, and never the top
/// margin while the area still has room for it. Each row is classified as
/// blank / label / digits, so a change in placement fails here with the shape
/// it produced rather than with a count.
#[test]
fn layout_gives_up_margins_before_the_header() {
    fn rows(height: u16) -> Vec<&'static str> {
        let mut clock = Clock::new(
            1,
            Style::default().fg(Color::Green),
            true,
            false,
            true,
            Some(chrono_tz::America::Belem),
            Vec::new(),
            vec!["default".to_string()],
        );
        let area = Rect::new(0, 0, 60, height);
        let mut buffer = Buffer::empty(area);
        clock.render(area, &mut buffer);

        (0..height)
            .map(|y| {
                let row: String = (0..area.width).map(|x| buffer[(x, y)].symbol()).collect();
                if row.contains('\u{2588}') {
                    "digitos"
                } else if row.trim().is_empty() {
                    "branco"
                } else {
                    "rotulo"
                }
            })
            .collect()
    }

    // The blank row under the header is never given up, so a header only
    // appears once its lines *and* that row fit above the digits.
    assert_eq!(rows(5), vec!["digitos"; 5]);
    assert_eq!(
        rows(6),
        vec!["digitos"; 6 - 1]
            .into_iter()
            .chain(["branco"])
            .collect::<Vec<_>>()
    );

    // Two spare rows: the date and its gap. The timezone is what goes first.
    assert_eq!(
        rows(7),
        vec!["rotulo", "branco", "digitos", "digitos", "digitos", "digitos", "digitos",]
    );

    // Three: both header lines, same single gap.
    assert_eq!(rows(8)[..3], ["rotulo", "rotulo", "branco"]);

    // Four buys a row under the digits before it buys one over the header:
    // what follows the clock is another block, and separating two blocks is
    // worth more than breathing room against the screen edge.
    assert_eq!(
        rows(9),
        vec![
            "rotulo", "rotulo", "branco", "digitos", "digitos", "digitos", "digitos", "digitos",
            "branco",
        ]
    );

    // Then the top margin, one row at a time, up to the two that match the two
    // separating the clock from the widgets below it.
    assert_eq!(rows(10)[..4], ["branco", "rotulo", "rotulo", "branco"]);
    for height in [11u16, 12, 14] {
        assert_eq!(
            rows(height)[..5],
            ["branco", "branco", "rotulo", "rotulo", "branco"],
            "altura {height} perdeu a margem do topo"
        );
    }

    // The gap between the header and the digits is one row at every height
    // that shows a header — that is the point of trimming instead of closing
    // it. Anything else makes the date look detached at some sizes.
    for height in 7..=24u16 {
        let shape = rows(height);
        let first_digit = shape.iter().position(|kind| *kind == "digitos").unwrap();
        assert_eq!(
            shape[first_digit - 1],
            "branco",
            "altura {height} colou o cabecalho nos digitos"
        );
        assert_eq!(
            shape[first_digit - 2],
            "rotulo",
            "altura {height} abriu mais de uma linha de espaco"
        );
    }

    // A tall area centers the clock again, with the header riding above it and
    // more than one blank row over that.
    let tall = rows(20);
    assert_eq!(tall[..4], ["branco"; 4]);
    assert_eq!(tall[4..7], ["rotulo", "rotulo", "branco"]);
    assert_eq!(tall[7], "digitos");
}
