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
mod tests;
