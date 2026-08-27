use crate::clock_text::font::bricks::BricksFont;
use crate::clock_text::font::Font;
use crate::clock_text::{ClockText, CHARACTER_SPACING};
use crate::config::ClockWidgetConfig;
use chrono::{Datelike, Local, NaiveDateTime, Utc};
use chrono_tz::Tz;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
};

use super::clock_widget::{
    clock_height_for_size, clock_size_for_area, ClockTheme, ClockWidgets, ThemeRegistry,
};
use super::render_centered;

pub(crate) struct Clock {
    pub size: u16,
    pub style: Style,
    pub show_date: bool,
    pub show_millis: bool,
    pub show_secs: bool,
    pub timezone: Option<Tz>,
    widgets_visible: bool,
    widgets: ClockWidgets,
}

impl Clock {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        size: u16,
        style: Style,
        show_date: bool,
        show_millis: bool,
        show_secs: bool,
        timezone: Option<Tz>,
        widgets: Vec<ClockWidgetConfig>,
        widget_themes: Vec<String>,
    ) -> Self {
        Self {
            size,
            style,
            show_date,
            show_millis,
            show_secs,
            timezone,
            widgets_visible: true,
            widgets: ClockWidgets::new(widgets, widget_themes),
        }
    }

    pub(crate) fn tick(&mut self) {
        self.widgets.tick();
    }

    pub(crate) fn scroll_widget_at(&mut self, column: u16, row: u16, delta: i16) {
        self.widgets.scroll_at(column, row, delta);
    }

    pub(crate) fn scroll_widget_popup(&mut self, delta: i16) {
        self.widgets.scroll_popup(delta);
    }

    pub(crate) fn scroll_active_widget_to_top(&mut self) {
        self.widgets.scroll_active_to_top();
    }

    pub(crate) fn scroll_active_widget_to_bottom(&mut self) {
        self.widgets.scroll_active_to_bottom();
    }

    pub(crate) fn cycle_widget_theme(&mut self) -> Option<String> {
        self.widgets.cycle_theme()
    }

    pub(crate) fn mark_theme_not_saved(&mut self) {
        self.widgets.mark_theme_not_saved();
    }

    pub(crate) fn cycle_widget_group(&mut self) {
        self.widgets.cycle_group();
    }

    pub(crate) fn toggle_widgets(&mut self) {
        self.widgets_visible = !self.widgets_visible;
        if !self.widgets_visible {
            self.widgets.hide_all();
        }
    }

    pub(crate) fn open_widget_popup_action(&mut self, key: char) -> bool {
        self.widgets.open_popup_action(key)
    }

    pub(crate) fn close_widget_popup(&mut self) {
        self.widgets.close_popup();
    }

    pub(crate) fn has_widget_popup_open(&self) -> bool {
        self.widgets.has_popup_open()
    }

    pub(crate) fn set_theme_registry(&mut self, registry: ThemeRegistry) {
        self.widgets.set_theme_registry(registry);
    }

    pub(crate) fn current_theme(&self) -> ClockTheme {
        self.widgets.current_clock_theme(self.style)
    }

    #[cfg(test)]
    pub(crate) fn current_widget_theme_for_test(&self) -> &str {
        self.widgets.current_theme_for_test()
    }

    #[cfg(test)]
    pub(crate) fn current_theme_for_test(&self) -> ClockTheme {
        self.current_theme()
    }

    #[cfg(test)]
    pub(crate) fn widgets_visible_for_test(&self) -> bool {
        self.widgets_visible
    }

    pub(crate) fn render(&mut self, area: Rect, buf: &mut Buffer) {
        let now = if let Some(ref tz) = self.timezone {
            Utc::now().with_timezone(tz).naive_local()
        } else {
            Local::now().naive_local()
        };
        let full_time_str = format_time(now, self.show_millis, self.show_secs);
        let short_time_str = format_time(now, false, false);
        let header = if self.show_date {
            Some(format_clock_header(now, self.timezone))
        } else {
            None
        };
        let header_lines = header
            .as_ref()
            .map(|text| text.lines().count() as u16)
            .unwrap_or(0);

        let plan = if self.widgets.is_empty() || !self.widgets_visible {
            self.plan_without_widgets(area, &full_time_str, &short_time_str)
        } else {
            self.plan_with_widgets(area, header_lines, &full_time_str, &short_time_str)
        };

        self.render_clock(plan.clock_area, buf, plan.time_str, header, plan.clock_size);
        if plan.render_widgets {
            let theme = self.current_theme();
            self.widgets.render(plan.widgets_area, area, buf, theme);
            self.widgets.render_popup(area, buf, theme);
        }

        let theme = self.current_theme();
        self.widgets.render_theme_popup(area, buf, theme);
    }

    /// Layout without widgets: the clock owns the whole area at the configured
    /// size, so only the string can change.
    fn plan_without_widgets<'a>(
        &self,
        area: Rect,
        full_time_str: &'a str,
        short_time_str: &'a str,
    ) -> ClockRenderPlan<'a> {
        ClockRenderPlan {
            time_str: self.time_str_for(area.width, self.size, full_time_str, short_time_str),
            clock_area: area,
            clock_size: self.size,
            widgets_area: area,
            render_widgets: false,
        }
    }

    /// Layout with widgets: the string is chosen first, then the layout is
    /// recomputed for it, because dropping the seconds frees width the clock
    /// can spend on a larger font.
    fn plan_with_widgets<'a>(
        &self,
        area: Rect,
        header_lines: u16,
        full_time_str: &'a str,
        short_time_str: &'a str,
    ) -> ClockRenderPlan<'a> {
        let layout = clock_widgets_layout(area, full_time_str.chars().count(), header_lines);
        let time_str = self.time_str_for(
            layout.clock_area.width,
            layout.clock_size,
            full_time_str,
            short_time_str,
        );
        let layout = if std::ptr::eq(time_str, full_time_str) {
            layout
        } else {
            clock_widgets_layout(area, time_str.chars().count(), header_lines)
        };

        ClockRenderPlan {
            time_str,
            clock_area: layout.clock_area,
            clock_size: layout.clock_size,
            widgets_area: layout.widgets_area,
            render_widgets: true,
        }
    }

    /// Picks the longest form that fits. Milliseconds are an explicit request
    /// for precision and are never dropped; seconds are.
    fn time_str_for<'a>(
        &self,
        width: u16,
        size: u16,
        full_time_str: &'a str,
        short_time_str: &'a str,
    ) -> &'a str {
        let droppable = self.show_secs && !self.show_millis;
        if droppable && !text_fits(full_time_str, size, width) {
            short_time_str
        } else {
            full_time_str
        }
    }
}

/// What `render` decided to draw, so the decision is made once and the drawing
/// reads it instead of recomputing it per branch.
struct ClockRenderPlan<'a> {
    time_str: &'a str,
    clock_area: Rect,
    clock_size: u16,
    widgets_area: Rect,
    render_widgets: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ClockWidgetsLayout {
    clock_area: Rect,
    widgets_area: Rect,
    clock_size: u16,
}

fn clock_widgets_layout(area: Rect, text_len: usize, header_lines: u16) -> ClockWidgetsLayout {
    let clock_height_budget = clock_height_budget(area.height);
    let sizing_area = Rect {
        height: clock_height_budget,
        ..area
    };
    let clock_size = clock_size_for_area(text_len, sizing_area, header_lines);
    let clock_height = clock_height_for_size(clock_size, header_lines)
        .min(clock_height_budget)
        .min(area.height);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(clock_height), Constraint::Min(0)])
        .split(area);

    ClockWidgetsLayout {
        clock_area: chunks[0],
        widgets_area: chunks[1],
        clock_size,
    }
}

fn clock_height_budget(area_height: u16) -> u16 {
    if area_height == 0 {
        0
    } else {
        (area_height / 2).max(1)
    }
}

fn format_time(now: NaiveDateTime, show_millis: bool, show_secs: bool) -> String {
    if show_millis {
        now.format("%H:%M:%S%.1f").to_string()
    } else if show_secs {
        now.format("%H:%M:%S").to_string()
    } else {
        now.format("%H:%M").to_string()
    }
}

/// Returns true when the given text fits inside `width` at the chosen font
/// `size`, including character spacing. Used to drop seconds (and the trailing
/// colon) before they end up partially clipped.
fn text_fits(text: &str, size: u16, width: u16) -> bool {
    let char_count = text.chars().count() as u16;
    if char_count == 0 {
        return true;
    }
    let font = BricksFont::new(size);
    let char_width = font.get_char_width().saturating_add(CHARACTER_SPACING);
    char_count
        .saturating_mul(char_width)
        .saturating_sub(CHARACTER_SPACING)
        <= width
}

// chrono's %A/%B are English-only unless the `unstable-locales` feature is
// enabled, and pulling that in to render two words is a poor trade: it changes
// the dependency surface for a fixed, twelve-entry table. Indexed by
// num_days_from_monday and by month-1, so both are total by construction.
const WEEKDAYS_PT_BR: [&str; 7] = [
    "segunda-feira",
    "terça-feira",
    "quarta-feira",
    "quinta-feira",
    "sexta-feira",
    "sábado",
    "domingo",
];

const MONTHS_PT_BR: [&str; 12] = [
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

// Portuguese does not capitalize weekday or month names in running text, but
// this string opens a header, so only the first grapheme is raised.
fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

// The timezone goes on its own line: the header is centered as a whole, and a
// long IANA name pushed the date off-center on narrow terminals.
fn format_clock_header(now: NaiveDateTime, timezone: Option<Tz>) -> String {
    let weekday = WEEKDAYS_PT_BR[now.weekday().num_days_from_monday() as usize];
    let month = MONTHS_PT_BR[(now.month() - 1) as usize];
    let mut title = format!(
        "{}, {} de {} de {}",
        capitalize_first(weekday),
        now.day(),
        month,
        now.year()
    );
    if let Some(tz) = timezone {
        title.push('\n');
        title.push_str(tz.name());
    }
    title
}

impl Clock {
    fn render_clock(
        &self,
        area: Rect,
        buf: &mut Buffer,
        time_str: &str,
        header: Option<String>,
        size: u16,
    ) {
        let font = BricksFont::new(size);
        let theme = self.current_theme();
        let text = ClockText::new(time_str.to_string(), &font, theme.clock_style);
        render_centered(area, buf, &text, header, None, theme.text_style);
    }
}

#[cfg(test)]
mod tests {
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
        let now =
            NaiveDateTime::parse_from_str("2026-06-07 01:41:24", "%Y-%m-%d %H:%M:%S").unwrap();

        assert_eq!(
            format_clock_header(now, None),
            "Domingo, 7 de junho de 2026"
        );
    }

    #[test]
    fn clock_header_puts_timezone_on_its_own_line() {
        let now =
            NaiveDateTime::parse_from_str("2026-06-07 01:41:24", "%Y-%m-%d %H:%M:%S").unwrap();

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
        let now =
            NaiveDateTime::parse_from_str("2026-06-07 01:41:24", "%Y-%m-%d %H:%M:%S").unwrap();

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
}
