use std::cell::Cell;

use unicode_width::UnicodeWidthChar;

use super::buffer::{Buffer, Pos};

const SCROLL_OFF: usize = 4;

#[derive(Debug, Default)]
pub struct View {
    top: Cell<usize>,
    left: Cell<usize>,
    height: Cell<usize>,
    width: Cell<usize>,
}

pub fn column_of(line: &str, col: usize) -> usize {
    line.chars().take(col).map(|c| c.width().unwrap_or(0)).sum()
}

impl View {
    pub fn top(&self) -> usize {
        self.top.get()
    }

    pub fn left(&self) -> usize {
        self.left.get()
    }

    pub fn height(&self) -> usize {
        self.height.get()
    }

    pub fn resize(&self, height: usize, width: usize) {
        self.height.set(height);
        self.width.set(width);
    }

    pub fn set_top(&self, top: usize, buffer: &Buffer) {
        self.top.set(top.min(buffer.last_row()));
    }

    pub fn scroll_into_view(&self, buffer: &Buffer, cursor: Pos) {
        let height = self.height.get();
        if height > 0 {
            let margin = SCROLL_OFF.min(height.saturating_sub(1) / 2);
            let mut top = self.top.get().min(buffer.last_row());
            if cursor.row < top + margin {
                top = cursor.row.saturating_sub(margin);
            }
            if cursor.row + margin >= top + height {
                top = cursor.row + margin + 1 - height;
            }
            self.top.set(top.min(buffer.len().saturating_sub(height)));
        }
        let width = self.width.get();
        if width > 1 {
            let column = column_of(buffer.line(cursor.row), cursor.col);
            let mut left = self.left.get();
            if column < left {
                left = column;
            }
            if column >= left + width - 1 {
                left = column + 2 - width;
            }
            self.left.set(left);
        }
    }
}
