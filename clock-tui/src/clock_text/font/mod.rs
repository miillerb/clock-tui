pub mod bricks;

use ratatui::{buffer::Buffer, layout::Rect, style::Style};

use super::CHARACTER_SPACING;

pub trait Font {
    fn get_char_width(&self) -> u16;
    fn get_char_height(&self) -> u16;

    /// Draws one character with its top-left cell at `(x, y)`, clipped to
    /// `area` rather than to the whole buffer: the clock shares its buffer
    /// with the widget rows below it, so a glyph that overflows must stop at
    /// the clock's own rectangle.
    fn draw_char_in_area(
        &self,
        c: char,
        x: u16,
        y: u16,
        area: Rect,
        style: Style,
        buf: &mut Buffer,
    );

    fn draw_str(&self, s: &str, area: Rect, style: Style, buf: &mut Buffer) {
        let mut x = area.x;
        let y = area.y;
        for c in s.chars() {
            if x.saturating_add(self.get_char_width()) > area.right() {
                break;
            }
            self.draw_char_in_area(c, x, y, area, style, buf);
            x = x
                .saturating_add(self.get_char_width())
                .saturating_add(CHARACTER_SPACING);
        }
    }
}
