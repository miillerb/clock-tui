//! Turning widget output into styled terminal text.
//!
//! Widget commands are ordinary programs that colour their own output, so the
//! ANSI escapes they emit have to become ratatui spans instead of being
//! printed literally or stripped away.

use std::iter::Peekable;
use std::str::Chars;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};

use super::ClockTheme;

pub(super) fn format_output(success: bool, stdout: Vec<u8>, stderr: Vec<u8>) -> String {
    let stdout = normalize_output(&String::from_utf8_lossy(&stdout));
    let stderr = normalize_output(&String::from_utf8_lossy(&stderr));

    if success {
        if stdout.is_empty() {
            "[ok]".to_string()
        } else {
            stdout
        }
    } else if stderr.is_empty() {
        format!("[error] {}", stdout)
    } else {
        format!("[error] {}", stderr)
    }
}

fn normalize_output(output: &str) -> String {
    output.replace('\r', "").trim_end().to_string()
}

pub(crate) fn widget_text(title: &str, output: &str, theme: ClockTheme) -> Text<'static> {
    // An explicitly empty title (`title = ""`) suppresses the title line so the
    // command output fully owns the widget area (e.g. self-rendered headers).
    let mut lines = if title.is_empty() {
        Vec::new()
    } else {
        vec![Line::from(vec![
            Span::styled("● ".to_string(), theme.widget_marker_style),
            Span::styled(title.to_string(), theme.widget_title_style),
        ])]
    };

    lines.extend(ansi_lines(output, theme.widget_style));
    Text::from(lines)
}

/// Reads a CSI sequence — everything after `ESC [` up to its final byte —
/// and returns the parameters and that byte. `None` when the output ended
/// mid-sequence, which a command killed by a timeout can produce.
fn read_csi(chars: &mut Peekable<Chars<'_>>) -> Option<(String, char)> {
    let mut sequence = String::new();
    for next in chars.by_ref() {
        if ('@'..='~').contains(&next) {
            return Some((sequence, next));
        }
        sequence.push(next);
    }
    None
}

/// Consumes an OSC sequence and discards it. OSC sets things like the window
/// title, which a widget has no business doing from inside its own frame.
fn skip_osc(chars: &mut Peekable<Chars<'_>>) {
    while let Some(next) = chars.next() {
        if next == '\x07' {
            return;
        }
        if next == '\x1b' && chars.peek() == Some(&'\\') {
            chars.next();
            return;
        }
    }
}

pub(super) fn ansi_lines(output: &str, base_style: Style) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut spans = Vec::new();
    let mut text = String::new();
    let mut style = base_style;
    let mut chars = output.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '\n' => {
                push_span(&mut spans, &mut text, style);
                lines.push(Line::from(std::mem::take(&mut spans)));
            }
            '\x1b' if chars.peek() == Some(&'[') => {
                chars.next();
                if let Some((sequence, 'm')) = read_csi(&mut chars) {
                    push_span(&mut spans, &mut text, style);
                    style = apply_sgr_sequence(style, base_style, &sequence);
                }
            }
            '\x1b' if chars.peek() == Some(&']') => {
                chars.next();
                skip_osc(&mut chars);
            }
            '\t' => text.push_str("    "),
            // Widget output can include logs or other externally influenced
            // text. Never pass raw C0/C1 controls through to the backend.
            _ if !ch.is_control() => text.push(ch),
            _ => {}
        }
    }

    push_span(&mut spans, &mut text, style);
    lines.push(Line::from(spans));
    lines
}

fn push_span(spans: &mut Vec<Span<'static>>, text: &mut String, style: Style) {
    if !text.is_empty() {
        spans.push(Span::styled(std::mem::take(text), style));
    }
}

fn apply_sgr_sequence(mut style: Style, base_style: Style, sequence: &str) -> Style {
    // Numeric SGR values are standardized ANSI escape codes. Keep the raw values
    // here so the match mirrors terminal documentation (0 reset, 30-37 fg, etc.).
    let values = parse_sgr_values(sequence);
    let mut idx = 0;

    while idx < values.len() {
        match values[idx] {
            0 => style = base_style,
            1 => style = style.add_modifier(Modifier::BOLD),
            2 => style = style.add_modifier(Modifier::DIM),
            3 => style = style.add_modifier(Modifier::ITALIC),
            4 => style = style.add_modifier(Modifier::UNDERLINED),
            7 => style = style.add_modifier(Modifier::REVERSED),
            9 => style = style.add_modifier(Modifier::CROSSED_OUT),
            21 | 24 => style = remove_sgr_modifier(style, Modifier::UNDERLINED),
            22 => style = remove_sgr_modifier(style, Modifier::BOLD | Modifier::DIM),
            23 => style = remove_sgr_modifier(style, Modifier::ITALIC),
            27 => style = remove_sgr_modifier(style, Modifier::REVERSED),
            29 => style = remove_sgr_modifier(style, Modifier::CROSSED_OUT),
            30..=37 => style = style.fg(ansi_color(values[idx], false)),
            39 => style.fg = base_style.fg,
            40..=47 => style = style.bg(ansi_color(values[idx] - 10, false)),
            49 => style.bg = base_style.bg,
            90..=97 => style = style.fg(ansi_color(values[idx] - 60, true)),
            100..=107 => style = style.bg(ansi_color(values[idx] - 70, true)),
            38 | 48 => {
                let Some((color, consumed)) = extended_sgr_color(&values, idx) else {
                    idx += 1;
                    continue;
                };
                style = if values[idx] == 38 {
                    style.fg(color)
                } else {
                    style.bg(color)
                };
                idx += consumed;
            }
            _ => {}
        }
        idx += 1;
    }

    style
}

/// Reads the color of an extended SGR sequence — `38`/`48` followed by `5;n`
/// (256-color) or `2;r;g;b` (truecolor) — and reports how many extra values it
/// consumed. Foreground and background differ only in which one they are, so
/// they share this.
fn extended_sgr_color(values: &[u16], idx: usize) -> Option<(Color, usize)> {
    let byte_at = |offset: usize| {
        values
            .get(idx + offset)
            .and_then(|value| u8::try_from(*value).ok())
    };

    match values.get(idx + 1) {
        Some(&5) => Some((Color::Indexed(byte_at(2)?), 2)),
        Some(&2) => Some((Color::Rgb(byte_at(2)?, byte_at(3)?, byte_at(4)?), 4)),
        _ => None,
    }
}

fn remove_sgr_modifier(mut style: Style, modifier: Modifier) -> Style {
    style.add_modifier.remove(modifier);
    style.sub_modifier.insert(modifier);
    style
}

fn parse_sgr_values(sequence: &str) -> Vec<u16> {
    if sequence.is_empty() {
        return vec![0];
    }

    sequence
        .split(';')
        .map(|value| value.parse::<u16>().unwrap_or(0))
        .collect()
}

fn ansi_color(value: u16, bright: bool) -> Color {
    match (value, bright) {
        (30, false) => Color::Black,
        (31, false) => Color::Red,
        (32, false) => Color::Green,
        (33, false) => Color::Yellow,
        (34, false) => Color::Blue,
        (35, false) => Color::Magenta,
        (36, false) => Color::Cyan,
        (37, false) => Color::Gray,
        (30, true) => Color::DarkGray,
        (31, true) => Color::LightRed,
        (32, true) => Color::LightGreen,
        (33, true) => Color::LightYellow,
        (34, true) => Color::LightBlue,
        (35, true) => Color::LightMagenta,
        (36, true) => Color::LightCyan,
        (37, true) => Color::White,
        _ => Color::Reset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_output_preserves_ansi_for_rendering() {
        let output = format_output(true, b"\x1b[2mok\x1b[0m\r\n".to_vec(), Vec::new());

        assert_eq!(output, "\x1b[2mok\x1b[0m");
    }

    #[test]
    fn ansi_lines_render_sgr_as_styled_spans() {
        let lines = ansi_lines(
            "\x1b[2m19 projects checked\x1b[0m\n\x1b[36m\x1b[1mrepo/name\x1b[0m",
            Style::default(),
        );

        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].spans[0].content, "19 projects checked");
        assert!(lines[0].spans[0].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(lines[1].spans[0].content, "repo/name");
        assert_eq!(lines[1].spans[0].style.fg, Some(Color::Cyan));
        assert!(lines[1].spans[0]
            .style
            .add_modifier
            .contains(Modifier::BOLD));
    }

    #[test]
    fn ansi_reset_restores_themed_widget_base_style() {
        let base_style = Style::default().fg(Color::LightCyan);
        let lines = ansi_lines("base \x1b[31mred\x1b[0m base", base_style);

        assert_eq!(lines[0].spans[0].style.fg, Some(Color::LightCyan));
        assert_eq!(lines[0].spans[1].style.fg, Some(Color::Red));
        assert_eq!(lines[0].spans[2].style.fg, Some(Color::LightCyan));
    }

    #[test]
    fn ansi_lines_skip_osc_terminated_by_st() {
        let lines = ansi_lines(
            "\x1b]8;;https://example.test\x1b\\repo/name\x1b]8;;\x1b\\ ok",
            Style::default(),
        );

        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].spans[0].content, "repo/name ok");
    }

    #[test]
    fn ansi_lines_strip_raw_control_characters() {
        let lines = ansi_lines("left\x07\x08\tcenter\u{009b}right", Style::default());

        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].spans[0].content, "left    centerright");
    }

    #[test]
    fn ansi_lines_render_common_sgr_attributes() {
        let lines = ansi_lines(
            "\x1b[3;4;9;42;48;5;196mstyled\x1b[23;24;29;49m plain",
            Style::default(),
        );

        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].spans[0].content, "styled");
        assert_eq!(lines[0].spans[0].style.bg, Some(Color::Indexed(196)));
        assert!(lines[0].spans[0]
            .style
            .add_modifier
            .contains(Modifier::ITALIC | Modifier::UNDERLINED | Modifier::CROSSED_OUT));
        assert_eq!(lines[0].spans[1].content, " plain");
        assert_eq!(lines[0].spans[1].style.bg, None);
        assert!(!lines[0].spans[1]
            .style
            .add_modifier
            .contains(Modifier::ITALIC | Modifier::UNDERLINED | Modifier::CROSSED_OUT));
    }
}
