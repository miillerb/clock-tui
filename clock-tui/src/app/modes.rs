mod clock;
mod clock_widget;
mod countdown;
mod pause;
mod stopwatch;
mod timer;

use std::cmp::min;
use std::fmt::Write as _;
use std::time::Instant;

use crate::clock_text::ClockText;
use chrono::Duration;
pub(crate) use clock::Clock;
pub(crate) use clock_widget::normalize_theme_name;
pub(crate) use clock_widget::ThemeRegistry;
pub(crate) use countdown::Countdown;
pub(crate) use pause::Pause;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    text::Span,
    widgets::{Paragraph, Widget},
};
pub(crate) use stopwatch::Stopwatch;
pub(crate) use timer::Timer;

pub(crate) const PAUSED_FOOTER: &str = "PAUSED (press <SPACE> to resume)";
const FLASH_PERIOD_MILLIS: i64 = 1000;
const FLASH_ON_MILLIS: i64 = 500;

#[derive(Copy, Clone)]
pub(crate) enum DurationFormat {
    /// Hours, minutes, seconds, deciseconds
    HourMinSecDeci,
    /// Hours, minutes, seconds
    HourMinSec,
}

fn format_duration(duration: Duration, format: DurationFormat) -> String {
    let is_neg = duration < Duration::zero();
    let duration = if is_neg { -duration } else { duration };

    let millis = duration.num_milliseconds();
    let seconds = millis / 1000;
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    let mut result = String::new();

    fn append_number(s: &mut String, num: i64) {
        if s.is_empty() {
            let _ = write!(s, "{}", num);
        } else {
            let _ = write!(s, "{:02}", num);
        }
    }

    if days > 0 {
        let _ = write!(result, "{}:", days);
    }
    if hours > 0 {
        append_number(&mut result, hours % 24);
        result.push(':');
    }
    append_number(&mut result, minutes % 60);
    result.push(':');

    if is_neg {
        result.insert(0, '-');
    }
    match format {
        DurationFormat::HourMinSecDeci => {
            let _ = write!(result, "{:02}.{}", seconds % 60, (millis % 1000) / 100);
        }
        DurationFormat::HourMinSec => {
            let _ = write!(result, "{:02}", seconds % 60);
        }
    }

    result
}

fn elapsed_since(started_at: Instant) -> Duration {
    Duration::from_std(started_at.elapsed()).unwrap_or(Duration::MAX)
}

fn should_flash(duration: Duration) -> bool {
    duration.num_milliseconds().abs() % FLASH_PERIOD_MILLIS < FLASH_ON_MILLIS
}

/// Draws `text` centered in `area`, with an optional header above and footer
/// below. Both labels are placed relative to the text block rather than to the
/// area, so they stay attached to the clock as its size changes.
/// Draws `text` centered in `area`, with an optional header above and footer
/// below. Both labels are placed relative to the text block rather than to the
/// area, so they stay attached to the clock as its size changes.
///
/// Height is spent header-first. The clock is the same five rows at every
/// terminal size, so centering it used to push the header off the top of a
/// short area and it vanished with no warning — the date and timezone are
/// there because the user asked for them, and they are the part that does not
/// come back by looking harder at the screen.
/// Blank rows between the header and the digits. One, everywhere: the gap is
/// what visually attaches the date to the clock, and a gap that changes with
/// the terminal height makes the two look like different blocks.
const HEADER_GAP: u16 = 1;

/// A row kept under the digits while the top margin is still affordable. What
/// sits below the clock is another block — the widgets — and the separation
/// between two blocks is worth more than breathing room against the screen
/// edge, so this is the last whitespace to go.
const BOTTOM_BREATHING: u16 = 1;

/// Blank rows over the header when the area can afford them. Two, matching the
/// two that separate the clock from the widgets below it, so the block sits
/// between equal margins instead of being pushed against the top edge.
const TOP_BREATHING: u16 = 2;

/// Draws `text` centered in `area`, with an optional header above and footer
/// below. Both labels are placed relative to the text block rather than to the
/// area, so they stay attached to the clock as its size changes.
///
/// Height is spent on the labels before the margins. The digits are the same
/// five rows at every terminal size, so centering them first used to push the
/// header off the top of a short area and it vanished with no warning — the
/// date, or a timer's title, is on screen because the user asked for it.
fn render_centered(
    area: Rect,
    buf: &mut Buffer,
    text: &ClockText,
    header: Option<String>,
    footer: Option<String>,
    label_style: Style,
) {
    let text_size = text.size();
    // The footer sits one blank row under the digits, so it costs two rows that
    // the header may neither displace nor be moved into.
    let reserve_below = if footer.is_some() { HEADER_GAP + 1 } else { 0 };
    let header = trim_header_to_fit(header, area.height, text_size.1, reserve_below);
    let header_lines = header_line_count(&header);

    let text_area = centered_text_area(area, text_size, header_lines, reserve_below);
    text.clone().render(text_area, buf);
    render_header(area, buf, header, text_area, label_style);
    render_footer(area, buf, footer, text_area, label_style);
}

fn header_line_count(header: &Option<String>) -> u16 {
    header
        .as_ref()
        .map(|text| text.lines().count() as u16)
        .unwrap_or(0)
}

/// Drops header lines that cannot fit above the clock, from the end. The date
/// is the first line and the timezone the second, so a terminal too short for
/// both keeps the date — the timezone is the one a user can infer.
/// Drops header lines that cannot fit above the digits, from the end. The date
/// is the first line and the timezone the second, so an area too short for
/// both keeps the date — the timezone is the one a user can infer.
///
/// The blank row between the header and the digits is counted as part of the
/// header's cost, not as a margin to give up: that gap is the same one row at
/// every terminal size, so the block reads the same whether it is centered in
/// a tall area or pinned to the top of a short one.
/// Drops header lines that do not fit above the digits, from the end. The date
/// is the first line and the timezone the second, so an area too short for
/// both keeps the date — the timezone is the one a user can infer.
///
/// Two things are counted as part of the header's cost rather than as margins
/// to give up. The blank row below it, so that gap is the same one row at
/// every terminal size. And `reserve_below`, so a header never displaces a
/// footer: on a paused timer the title would be taking the place of "PAUSED",
/// trading configuration for live state.
fn trim_header_to_fit(
    header: Option<String>,
    area_height: u16,
    text_height: u16,
    reserve_below: u16,
) -> Option<String> {
    let header = header?;
    let room = area_height
        .saturating_sub(text_height)
        .saturating_sub(HEADER_GAP)
        .saturating_sub(reserve_below) as usize;
    if room == 0 {
        return None;
    }
    if header.lines().count() <= room {
        return Some(header);
    }
    Some(header.lines().take(room).collect::<Vec<_>>().join("\n"))
}

/// Where the header's first row goes: one row above the clock when there is
/// room to spare, flush against it when there is not, and nowhere when even
/// that does not fit.
/// Where the header's first row goes: always `HEADER_GAP` rows above the
/// digits, since `trim_header_to_fit` has already guaranteed the room for it.
fn header_first_row(area: Rect, text_area: Rect, lines: u16) -> Option<u16> {
    let needed = lines + HEADER_GAP;
    (text_area.top() >= area.top() + needed).then(|| text_area.top() - needed)
}

/// Centers the text block, then moves it down far enough for the header to
/// exist: first to leave a blank row between them, and failing that to sit
/// directly under it. The clock is clipped at the bottom rather than the
/// header being dropped at the top.
/// Centers the text block, then moves it down as far as the header needs.
///
/// There are three placements, best first, and the first one that fits wins:
///
/// - `roomy` — a blank row above the header and another between it and the
///   digits. This is the layout `clock_vertical_padding` reserves room for,
///   and the one a comfortable terminal shows.
/// - `spaced` — header against the top edge, blank row before the digits.
/// - `flush` — header against the top edge, digits immediately below.
///
/// `reserve_below` keeps the footer's rows out of what the header may take. A
/// block already past `roomy` is left alone: on a tall area the digits stay
/// centered, which is what they have always done.
/// Centers the text block, then moves it down as far as the header needs.
///
/// Two placements, best first: `roomy` leaves a blank row above the header as
/// well as the mandatory one below it, and `tight` puts the header against the
/// top edge. The gap under the header is never one of the things given up —
/// `trim_header_to_fit` drops a header line before that happens — so the
/// distance between the timezone and the digits is the same everywhere.
///
/// `reserve_below` keeps the footer's rows out of what the header may take. A
/// block already past `roomy` is left alone: on a tall area the digits stay
/// centered, which is what they have always done.
/// Centers the text block, then moves it down as far as the header needs.
///
/// Two placements, best first: `roomy` leaves a blank row above the header as
/// well as the mandatory one below it, and `tight` puts the header against the
/// top edge. `roomy` also has to leave a row under the digits — when the area
/// is squeezed below what the block wants, the margin against the screen edge
/// is worth less than the one separating the clock from whatever is under it,
/// so the top one goes first.
///
/// The gap under the header is never given up: `trim_header_to_fit` drops a
/// header line before that happens, so the distance between the timezone and
/// the digits is the same everywhere.
///
/// `reserve_below` keeps a footer's rows out of what the header may take. A
/// block already past `roomy` is left alone: on a tall area the digits stay
/// centered, which is what they have always done.
/// Centers the text block, then moves it down as far as the header needs.
///
/// The placements are tried widest first: `TOP_BREATHING` blank rows above the
/// header down to none, each also having to leave `BOTTOM_BREATHING` under the
/// digits. The bottom row outranks every row above the header — what follows
/// the clock is another block, and separating two blocks is worth more than
/// breathing room against the screen edge — so the top margin is spent first
/// and the row below survives to the end.
///
/// The gap under the header is never given up: `trim_header_to_fit` drops a
/// header line before that happens, so the distance between the timezone and
/// the digits is the same everywhere.
///
/// `reserve_below` keeps a footer's rows out of what the header may take. A
/// block already past the widest placement is left alone: on a tall area the
/// digits stay centered, which is what they have always done.
fn centered_text_area(
    area: Rect,
    text_size: (u16, u16),
    header_lines: u16,
    reserve_below: u16,
) -> Rect {
    let mut text_area = Rect {
        x: area.x + (area.width.saturating_sub(text_size.0)) / 2,
        y: area.y + (area.height.saturating_sub(text_size.1)) / 2,
        width: min(text_size.0, area.width),
        height: min(text_size.1, area.height),
    };
    if header_lines == 0 {
        return text_area;
    }

    let flush = area.top() + header_lines + HEADER_GAP;
    let widest = flush + TOP_BREATHING;
    if text_area.top() >= widest {
        return text_area;
    }

    let fits = |top: u16, below: u16| {
        top.saturating_add(text_area.height)
            .saturating_add(reserve_below)
            .saturating_add(below)
            <= area.bottom()
    };
    text_area.y = (0..=TOP_BREATHING)
        .rev()
        .map(|above| flush + above)
        .find(|&top| fits(top, BOTTOM_BREATHING))
        .unwrap_or(flush);
    text_area
}

fn render_label_centered(area: Rect, buf: &mut Buffer, text: &str, top: u16, style: Style) {
    // Character count, not byte length: an accented pt-BR header such as
    // "Sábado, 1 de março de 2026" is longer in bytes than on screen, and byte
    // length shifts it left of center by exactly the accent count.
    let text_len = text.chars().count() as u16;
    let para_area = Rect {
        x: area.left() + (area.width.saturating_sub(text_len)) / 2,
        y: top,
        width: min(text_len, area.width),
        height: min(1, area.height),
    };
    Paragraph::new(Span::from(text))
        .style(style)
        .render(para_area, buf);
}

/// A multi-line header stacks upward from the row just above the clock, so the
/// single-line case lands on exactly the row it always did.
/// A multi-line header stacks upward from the row just above the clock, so the
/// single-line case lands on exactly the row it always did.
fn render_header(
    area: Rect,
    buf: &mut Buffer,
    header: Option<String>,
    text_area: Rect,
    style: Style,
) {
    let Some(header) = header else { return };
    let lines = header.lines().count() as u16;
    let Some(first_row) = header_first_row(area, text_area, lines) else {
        return;
    };

    for (offset, line) in header.lines().enumerate() {
        render_label_centered(area, buf, line, first_row + offset as u16, style);
    }
}

fn render_footer(
    area: Rect,
    buf: &mut Buffer,
    footer: Option<String>,
    text_area: Rect,
    style: Style,
) {
    let Some(footer) = footer else { return };
    if area.bottom() >= text_area.bottom() + 2 {
        render_label_centered(area, buf, &footer, text_area.bottom() + 1, style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_duration_supports_deciseconds() {
        assert_eq!(
            format_duration(
                Duration::milliseconds(65_432),
                DurationFormat::HourMinSecDeci
            ),
            "1:05.4"
        );
    }

    #[test]
    fn format_duration_supports_no_fractional_seconds() {
        assert_eq!(
            format_duration(Duration::seconds(65), DurationFormat::HourMinSec),
            "1:05"
        );
    }

    #[test]
    fn format_duration_supports_hours_days_and_negative_values() {
        let duration =
            Duration::days(1) + Duration::hours(2) + Duration::minutes(3) + Duration::seconds(4);

        assert_eq!(
            format_duration(duration, DurationFormat::HourMinSecDeci),
            "1:02:03:04.0"
        );
        assert_eq!(
            format_duration(-Duration::seconds(65), DurationFormat::HourMinSecDeci),
            "-1:05.0"
        );
    }

    #[test]
    fn should_flash_uses_first_half_of_each_second() {
        assert!(should_flash(Duration::milliseconds(-499)));
        assert!(!should_flash(Duration::milliseconds(-500)));
    }

    #[test]
    fn render_centered_applies_header_footer_style() {
        use crate::clock_text::font::bricks::BricksFont;
        use ratatui::style::Color;

        let area = ratatui::layout::Rect::new(0, 0, 40, 12);
        let mut buffer = Buffer::empty(area);
        let font = BricksFont::new(1);
        let text = ClockText::new("12".to_string(), &font, Style::default());

        render_centered(
            area,
            &mut buffer,
            &text,
            Some("Header".to_string()),
            Some("Footer".to_string()),
            Style::default().fg(Color::LightYellow),
        );

        // Row 2, not 1: the block keeps two blank rows over the header when the
        // area can afford them, matching the two under the digits.
        let header_x = area.x + (area.width - "Header".len() as u16) / 2;
        assert_eq!(buffer[(header_x, 2)].style().fg, Some(Color::LightYellow));
    }

    fn row_text(buffer: &Buffer, area: ratatui::layout::Rect, row: u16) -> String {
        (area.left()..area.right())
            .map(|x| buffer[(x, row)].symbol())
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    #[test]
    fn render_centered_stacks_a_multi_line_header() {
        use crate::clock_text::font::bricks::BricksFont;

        let area = ratatui::layout::Rect::new(0, 0, 40, 14);
        let mut buffer = Buffer::empty(area);
        let font = BricksFont::new(1);
        let text = ClockText::new("12".to_string(), &font, Style::default());

        render_centered(
            area,
            &mut buffer,
            &text,
            Some("Domingo\nAmerica/Belem".to_string()),
            None,
            Style::default(),
        );

        let rendered: Vec<String> = (0..area.height)
            .map(|row| row_text(&buffer, area, row))
            .collect();
        let date_row = rendered
            .iter()
            .position(|line| line.trim() == "Domingo")
            .expect("linha da data deveria estar na tela");
        let tz_row = rendered
            .iter()
            .position(|line| line.trim() == "America/Belem")
            .expect("linha do timezone deveria estar na tela");

        // A ordem importa: o timezone fica logo abaixo da data, nao acima dela.
        assert_eq!(tz_row, date_row + 1);
    }

    #[test]
    fn render_centered_centers_by_char_not_byte() {
        use crate::clock_text::font::bricks::BricksFont;

        let area = ratatui::layout::Rect::new(0, 0, 40, 14);
        let mut buffer = Buffer::empty(area);
        let font = BricksFont::new(1);
        let text = ClockText::new("12".to_string(), &font, Style::default());

        // "Sábado, 1 de março de 2026" tem 26 caracteres e 28 bytes: centrar
        // por len() deslocaria a linha um caractere para a esquerda.
        let header = "Sábado, 1 de março de 2026";
        render_centered(
            area,
            &mut buffer,
            &text,
            Some(header.to_string()),
            None,
            Style::default(),
        );

        assert_eq!(header.len(), 28);
        assert_eq!(header.chars().count(), 26);

        let row = (0..area.height)
            .find(|row| row_text(&buffer, area, *row).contains("Sábado"))
            .expect("cabecalho deveria estar na tela");
        let line = row_text(&buffer, area, row);
        let leading = line.chars().take_while(|c| *c == ' ').count() as u16;

        assert_eq!(leading, (area.width - header.chars().count() as u16) / 2);
    }
}
