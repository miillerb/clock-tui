use ratatui::{buffer::Buffer, layout::Rect, style::Style};

use crate::clock_text::{point::Point, CHARACTER_SPACING};

use super::Font;

pub struct BricksFont {
    pub size: u16,
}

const GLYPH_COLUMNS: u16 = 6;
const GLYPH_ROWS: u16 = 5;

impl BricksFont {
    pub fn new(size: u16) -> Self {
        Self { size }
    }

    /// each row is represented with a vector of numbers:
    ///   the odd indexed items represent the lenght of "off",
    ///   the even indexed items represent the lenght of "on".
    /// For exmaple:
    ///   vec![0, 6] is  "██████"
    ///   vec![2, 2] is  "  ██"
    ///   vec![0, 2, 2, 2] is  "██  ██"
    fn draw_row(
        start: Point,
        row: Vec<u16>,
        size: u16,
        style: Style,
        area_right: u16,
        area_bottom: u16,
        buf: &mut Buffer,
    ) {
        let mut p = start;
        let mut on = false;
        for len in row {
            let len = len.saturating_mul(size);
            if p.0 >= area_right {
                break;
            }

            if on {
                let s = std::cmp::min(len, area_right - p.0);
                let line = "█".repeat(s as usize);
                for r in 0..size {
                    let y = p.1 + r;
                    if y >= area_bottom {
                        break;
                    }
                    buf.set_string(p.0, y, line.as_str(), style);
                }
            }

            p.0 = p.0.saturating_add(len);
            on = !on;
        }
    }

    fn get_char_matrix(c: char) -> Option<[Vec<u16>; 5]> {
        match c {
            '0' => Some([
                vec![0, 6],
                vec![0, 2, 2, 2],
                vec![0, 2, 2, 2],
                vec![0, 2, 2, 2],
                vec![0, 6],
            ]),
            '1' => Some([vec![0, 4], vec![2, 2], vec![2, 2], vec![2, 2], vec![0, 6]]),
            '2' => Some([vec![0, 6], vec![4, 2], vec![0, 6], vec![0, 2], vec![0, 6]]),
            '3' => Some([vec![0, 6], vec![4, 2], vec![0, 6], vec![4, 2], vec![0, 6]]),
            '4' => Some([
                vec![0, 2, 2, 2],
                vec![0, 2, 2, 2],
                vec![0, 6],
                vec![4, 2],
                vec![4, 2],
            ]),
            '5' => Some([vec![0, 6], vec![0, 2], vec![0, 6], vec![4, 2], vec![0, 6]]),
            '6' => Some([
                vec![0, 6],
                vec![0, 2],
                vec![0, 6],
                vec![0, 2, 2, 2],
                vec![0, 6],
            ]),
            '7' => Some([vec![0, 6], vec![4, 2], vec![4, 2], vec![4, 2], vec![4, 2]]),
            '8' => Some([
                vec![0, 6],
                vec![0, 2, 2, 2],
                vec![0, 6],
                vec![0, 2, 2, 2],
                vec![0, 6],
            ]),
            '9' => Some([
                vec![0, 6],
                vec![0, 2, 2, 2],
                vec![0, 6],
                vec![4, 2],
                vec![0, 6],
            ]),
            ':' => Some([vec![], vec![2, 2], vec![], vec![2, 2], vec![]]),
            '.' => Some([vec![], vec![], vec![], vec![], vec![2, 2]]),
            '-' => Some([vec![], vec![], vec![0, 6], vec![], vec![]]),
            _ => None,
        }
    }

    fn draw_char_in_area(
        &self,
        c: char,
        x: u16,
        y: u16,
        area: Rect,
        style: Style,
        buf: &mut Buffer,
    ) {
        if let Some(matrix) = Self::get_char_matrix(c) {
            let mut start = Point(x, y);
            for row in matrix {
                Self::draw_row(
                    start,
                    row,
                    self.size,
                    style,
                    area.right(),
                    area.bottom(),
                    buf,
                );
                start.1 += self.size;
            }
        }
    }
}

impl Font for BricksFont {
    fn get_char(&self, _c: char) -> Option<&[Point]> {
        None // We don't use points for BricksFont
    }

    fn get_char_width(&self) -> u16 {
        GLYPH_COLUMNS.saturating_mul(self.size)
    }

    fn get_char_height(&self) -> u16 {
        GLYPH_ROWS.saturating_mul(self.size)
    }

    fn draw_char(&self, c: char, x: u16, y: u16, style: Style, buf: &mut Buffer) {
        self.draw_char_in_area(c, x, y, buf.area, style, buf);
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(buf: &Buffer, area: Rect) -> Vec<String> {
        (area.top()..area.bottom())
            .map(|y| {
                (area.left()..area.right())
                    .map(|x| buf[(x, y)].symbol())
                    .collect()
            })
            .collect()
    }

    // Regra do projeto: o mostrador só pode emitir bloco cheio. Meio bloco
    // (`▀`/`▄`) só alinha com a grade de células em parte das fontes de
    // terminal, então o mesmo dígito sai íntegro num terminal e costurado
    // noutro. Ver AGENTS.md, seção "Mostrador do relógio".
    #[test]
    fn renders_digits_with_full_blocks_only() {
        let font = BricksFont::new(1);
        let area = Rect::new(0, 0, GLYPH_COLUMNS, GLYPH_ROWS);

        for c in "0123456789:.-".chars() {
            let mut buf = Buffer::empty(area);
            font.draw_str(&c.to_string(), area, Style::default(), &mut buf);

            for line in rows(&buf, area) {
                assert!(
                    line.chars().all(|ch| ch == '█' || ch == ' '),
                    "glifo {c:?} usou meio bloco: {line:?}"
                );
            }
        }
    }

    #[test]
    fn glyphs_are_six_columns_by_five_rows() {
        let font = BricksFont::new(1);
        assert_eq!(font.get_char_width(), 6);
        assert_eq!(font.get_char_height(), 5);

        let font = BricksFont::new(2);
        assert_eq!(font.get_char_width(), 12);
        assert_eq!(font.get_char_height(), 10);
    }

    #[test]
    fn renders_zero_as_a_hollow_block() {
        let font = BricksFont::new(1);
        let area = Rect::new(0, 0, GLYPH_COLUMNS, GLYPH_ROWS);
        let mut buf = Buffer::empty(area);

        font.draw_str("0", area, Style::default(), &mut buf);

        assert_eq!(
            rows(&buf, area),
            vec!["██████", "██  ██", "██  ██", "██  ██", "██████"]
        );
    }

    #[test]
    fn draw_str_respects_render_area_right_edge() {
        let font = BricksFont::new(2);
        let area = Rect::new(1, 0, 28, 10);
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));

        font.draw_str("99", area, Style::default(), &mut buf);

        for y in area.top()..area.bottom() {
            for x in area.right()..buf.area.right() {
                assert_eq!(buf[(x, y)].symbol(), " ");
            }
        }
    }
}
