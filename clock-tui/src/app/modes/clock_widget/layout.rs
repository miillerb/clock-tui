//! Geometry: how many widgets fit, how large the clock may be, and how much
//! room each widget's text needs.
//!
//! Terminal cells are about twice as tall as they are wide, so a "square"
//! terminal is one whose character grid is roughly 2:1. Every threshold here
//! is expressed against that corrected aspect rather than against raw columns
//! and rows.

use ratatui::layout::Rect;
use ratatui::style::Style;

use super::ansi::widget_text;
use super::{
    ClockTheme, CELL_HEIGHT_TO_WIDTH_RATIO, CLOCK_BOTTOM_MARGIN, CLOCK_CHARACTER_SPACING,
    CLOCK_GLYPH_COLUMNS, CLOCK_GLYPH_ROWS, CLOCK_HEADER_GAP, CLOCK_HORIZONTAL_MARGIN,
    CLOCK_TOP_MARGIN, SQUARE_TERMINAL_WIDGETS, ULTRAWIDE_TERMINAL_ASPECT,
    ULTRAWIDE_TERMINAL_WIDGETS, WIDE_TERMINAL_ASPECT, WIDE_TERMINAL_WIDGETS,
};

// One explicit column supplements the widgets' own side padding. Without it,
// content that reaches the edge reads as a single-column gap in a compact
// terminal even though the two padded viewports are adjacent.
pub(super) const WIDGET_COLUMN_SPACING: u16 = 1;
// Each widget keeps its content one column away from its edges. The row layout
// adds the explicit spacing between neighboring viewports.
const WIDGET_SIDE_PADDING: u16 = 1;
const WIDGET_VERTICAL_PADDING: u16 = 1;

pub(super) fn rect_contains(area: Rect, column: u16, row: u16) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

pub(super) fn widget_text_height(title: &str, output: &str, width: u16) -> u16 {
    let width = width.max(1) as usize;
    let total = widget_text(
        title,
        output,
        ClockTheme::named("default", Style::default()),
    )
    .lines
    .iter()
    .fold(0usize, |total, line| {
        total.saturating_add(line.width().max(1).div_ceil(width))
    });

    total.min(u16::MAX as usize) as u16
}

/// Height a bottom-positioned widget needs to show its full output inside a
/// full-width band: wrapped text height at the band's content width, plus the
/// vertical padding `padded_widget_area` will trim.
pub(super) fn bottom_widget_height(title: &str, output: &str, band_width: u16) -> u16 {
    let x_padding = u16::from(band_width > 2);
    let content_width = band_width.saturating_sub(x_padding * 2).max(1);
    widget_text_height(title, output, content_width).saturating_add(2)
}

pub(super) fn padded_widget_area(area: Rect) -> Rect {
    let x_padding = WIDGET_SIDE_PADDING * u16::from(area.width > 2);
    let y_padding = WIDGET_VERTICAL_PADDING * u16::from(area.height > 2);

    Rect {
        x: area.x + x_padding,
        y: area.y + y_padding,
        width: area.width.saturating_sub(x_padding * 2),
        height: area.height.saturating_sub(y_padding * 2),
    }
}

pub(crate) fn visible_widget_count(area: Rect, configured_count: usize) -> usize {
    configured_count.min(max_widgets_for_area(area))
}

pub(crate) fn max_widgets_for_area(area: Rect) -> usize {
    let height = area.height.max(1) as f32;
    let aspect = area.width as f32 / (height * CELL_HEIGHT_TO_WIDTH_RATIO);

    if aspect < WIDE_TERMINAL_ASPECT {
        SQUARE_TERMINAL_WIDGETS
    } else if aspect < ULTRAWIDE_TERMINAL_ASPECT {
        WIDE_TERMINAL_WIDGETS
    } else {
        ULTRAWIDE_TERMINAL_WIDGETS
    }
}

pub(crate) fn clock_size_for_area(text_len: usize, area: Rect, header_lines: u16) -> u16 {
    if text_len == 0 {
        return 1;
    }

    let spacing = CLOCK_CHARACTER_SPACING.saturating_mul(text_len.saturating_sub(1) as u16);
    let width_budget =
        area.width
            .saturating_sub(spacing.saturating_add(CLOCK_HORIZONTAL_MARGIN)) as usize;
    let width_size = width_budget / (CLOCK_GLYPH_COLUMNS * text_len);

    let height_budget = area
        .height
        .saturating_sub(clock_vertical_padding(header_lines)) as usize;
    let height_size = height_budget / CLOCK_GLYPH_ROWS;

    width_size.min(height_size).max(1) as u16
}

pub(crate) fn clock_height_for_size(size: u16, header_lines: u16) -> u16 {
    size.saturating_mul(CLOCK_GLYPH_ROWS as u16)
        .saturating_add(clock_vertical_padding(header_lines))
}

// The block around the digits, spelled out: a margin row, the header, the row
// under it, and two rows below. So an extra header line costs exactly one more
// row, and what sits under the digits does not move with it.
//
// It used to be two rows per header line, from a single constant of 4, because
// render_centered centered the digits inside this block and an odd padding
// rounded the header out of the area entirely. It no longer centers blindly —
// the header is placed first and the digits move down for it — so the padding
// no longer has to be even and the parts can be named.
fn clock_vertical_padding(header_lines: u16) -> u16 {
    let above = if header_lines > 0 {
        CLOCK_TOP_MARGIN
            .saturating_add(header_lines)
            .saturating_add(CLOCK_HEADER_GAP)
    } else {
        CLOCK_TOP_MARGIN
    };
    above.saturating_add(CLOCK_BOTTOM_MARGIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_widgets_follows_terminal_aspect_ratio() {
        assert_eq!(max_widgets_for_area(Rect::new(0, 0, 100, 50)), 2);
        assert_eq!(max_widgets_for_area(Rect::new(0, 0, 160, 45)), 4);
        assert_eq!(max_widgets_for_area(Rect::new(0, 0, 240, 50)), 6);
    }

    #[test]
    fn compact_rows_keep_the_explicit_column_between_widget_padding() {
        use ratatui::layout::{Constraint, Direction, Layout};

        for width in 20..=141 {
            let chunks = Layout::default()
                .direction(Direction::Horizontal)
                .spacing(WIDGET_COLUMN_SPACING)
                .constraints([Constraint::Ratio(1, 2); 2])
                .split(Rect::new(0, 0, width, 20));
            let left = padded_widget_area(chunks[0]);
            let right = padded_widget_area(chunks[1]);
            let left_content_end = left.x + left.width;

            assert_eq!(right.x - left_content_end, 3, "largura {width}");
        }
    }

    #[test]
    fn widget_text_height_saturates_for_large_wrapped_lines() {
        let output = "x".repeat(u16::MAX as usize + 1);

        assert_eq!(widget_text_height("huge", &output, 1), u16::MAX);
    }

    #[test]
    fn clock_size_fits_width_and_height() {
        let area = Rect::new(0, 0, 80, 20);
        let size = clock_size_for_area(8, area, 1);
        let width = 8 * (CLOCK_GLYPH_COLUMNS as u16 * size + CLOCK_CHARACTER_SPACING)
            - CLOCK_CHARACTER_SPACING;
        let height = clock_height_for_size(size, 1);

        assert!(width <= area.width);
        assert!(height <= area.height);
    }

    #[test]
    fn clock_size_leaves_vertical_breathing_without_header() {
        let area = Rect::new(0, 0, 500, 25);
        let size = clock_size_for_area(8, area, 0);
        let height = clock_height_for_size(size, 0);

        assert!(height <= area.height);
        assert_eq!(size, 4);
    }

    #[test]
    fn clock_size_handles_tiny_areas() {
        assert_eq!(clock_size_for_area(8, Rect::new(0, 0, 1, 1), 1), 1);
    }
}
