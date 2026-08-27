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
fn render_centered(
    area: Rect,
    buf: &mut Buffer,
    text: &ClockText,
    header: Option<String>,
    footer: Option<String>,
    label_style: Style,
) {
    let text_area = centered_text_area(area, text.size(), header_line_count(&header));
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

/// Centers the text block, then nudges it down one row when the header would
/// otherwise sit flush against the top border with room to spare below.
fn centered_text_area(area: Rect, text_size: (u16, u16), header_lines: u16) -> Rect {
    let mut text_area = Rect {
        x: area.x + (area.width.saturating_sub(text_size.0)) / 2,
        y: area.y + (area.height.saturating_sub(text_size.1)) / 2,
        width: min(text_size.0, area.width),
        height: min(text_size.1, area.height),
    };

    if header_lines > 0
        && area.top() + 1 + header_lines == text_area.top()
        && text_area.bottom() < area.bottom()
    {
        text_area.y += 1;
    }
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
fn render_header(
    area: Rect,
    buf: &mut Buffer,
    header: Option<String>,
    text_area: Rect,
    style: Style,
) {
    let Some(header) = header else { return };
    let lines = header.lines().count() as u16;
    if area.top() + 1 + lines > text_area.top() {
        return;
    }

    let first_row = text_area.top() - 1 - lines;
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

        let header_x = area.x + (area.width - "Header".len() as u16) / 2;
        assert_eq!(buffer[(header_x, 1)].style().fg, Some(Color::LightYellow));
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
