use unicode_width::UnicodeWidthChar;

use super::buffer::Pos;
use super::command::Scroll;
use super::view::column_of;
use super::{Editor, EditorMode};

impl Editor {
    fn position_at(&self, column: usize, row: usize) -> Pos {
        let rows = self
            .layout()
            .screen_rows(self.view.top(), self.view.height());
        let Some(screen) = rows.get(row).or(rows.last()) else {
            return self.cursor;
        };
        let line = self.buffer.line(screen.row);
        let left = if self.wrap { 0 } else { self.view.left() };
        let wanted = column + left + column_of(line, screen.start);
        let mut used = 0;
        let col = line
            .chars()
            .position(|c| {
                used += c.width().unwrap_or(0);
                used > wanted
            })
            .unwrap_or_else(|| line.chars().count());
        Pos::new(screen.row, col)
    }

    pub fn click(&mut self, column: usize, row: usize) {
        self.pending.clear();
        self.jump = None;
        if matches!(self.mode, EditorMode::Visual { .. }) {
            self.mode = EditorMode::Normal;
        }
        self.set_cursor(self.position_at(column, row));
        self.normalize_cursor();
        self.keep_cursor_visible();
    }

    pub fn drag(&mut self, column: usize, row: usize) {
        let target = self.position_at(column, row);
        if self.mode == EditorMode::Insert || target == self.cursor {
            return;
        }
        if self.mode == EditorMode::Normal {
            self.anchor = self.cursor;
            self.mode = EditorMode::Visual { line: false };
        }
        self.set_cursor(target);
        self.normalize_cursor();
        self.keep_cursor_visible();
    }

    pub fn scroll_lines(&mut self, lines: isize) {
        let scroll = if lines > 0 {
            Scroll::LineDown
        } else {
            Scroll::LineUp
        };
        self.scroll(scroll, lines.unsigned_abs());
        self.keep_cursor_visible();
    }
}
