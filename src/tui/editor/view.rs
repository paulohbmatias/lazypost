use std::cell::Cell;

use unicode_width::UnicodeWidthChar;

use super::buffer::{Buffer, Pos};
use super::fold::Folds;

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

pub fn breaks(line: &str, width: usize) -> Vec<usize> {
    let mut starts = vec![0];
    let width = width.max(1);
    let mut used = 0;
    for (index, ch) in line.chars().enumerate() {
        let cell = ch.width().unwrap_or(0);
        if used + cell > width && used > 0 {
            starts.push(index);
            used = 0;
        }
        used += cell;
    }
    starts
}

pub struct ScreenRow {
    pub row: usize,
    pub start: usize,
    pub end: usize,
    pub first: bool,
    pub folded: Option<usize>,
}

pub struct Layout<'a> {
    pub buffer: &'a Buffer,
    pub folds: &'a Folds,
    pub wrap: Option<usize>,
}

impl Layout<'_> {
    pub fn segments(&self, row: usize) -> Vec<usize> {
        match self.wrap {
            Some(width) if self.folds.closed_at(row).is_none() => {
                breaks(self.buffer.line(row), width)
            }
            _ => vec![0],
        }
    }

    pub fn screen_rows(&self, top: usize, height: usize) -> Vec<ScreenRow> {
        let mut rows = Vec::new();
        let mut row = Some(top.min(self.buffer.last_row()));
        while let Some(current) = row.filter(|_| rows.len() < height) {
            let len = self.buffer.line_len(current);
            let folded = self.folds.closed_at(current).map(|fold| fold.len());
            let starts = self.segments(current);
            for (index, start) in starts.iter().enumerate() {
                rows.push(ScreenRow {
                    row: current,
                    start: *start,
                    end: starts.get(index + 1).copied().unwrap_or(len),
                    first: index == 0,
                    folded,
                });
            }
            row = self.next(current);
        }
        rows.truncate(height);
        rows
    }

    pub fn height_of(&self, row: usize) -> usize {
        match self.wrap {
            Some(_) => self.segments(row).len(),
            None => 1,
        }
    }

    pub fn segment_of(&self, pos: Pos) -> usize {
        if self.wrap.is_none() || self.folds.closed_at(pos.row).is_some() {
            return 0;
        }
        let starts = self.segments(pos.row);
        starts
            .partition_point(|start| *start <= pos.col)
            .saturating_sub(1)
    }

    pub fn next(&self, row: usize) -> Option<usize> {
        self.folds.next_visible(row, self.buffer.last_row())
    }

    pub fn previous(&self, row: usize) -> Option<usize> {
        self.folds.previous_visible(row)
    }

    fn distance(&self, top: usize, cursor: Pos, cap: usize) -> Option<usize> {
        let mut row = top;
        let mut rows = 0;
        while row < cursor.row {
            rows += self.height_of(row);
            if rows > cap {
                return None;
            }
            row = self.next(row)?;
        }
        Some(rows + self.segment_of(cursor))
    }

    fn back(&self, cursor: Pos, rows: usize) -> usize {
        let mut top = cursor.row;
        let mut used = self.segment_of(cursor);
        while used < rows {
            let Some(previous) = self.previous(top) else {
                break;
            };
            used += self.height_of(previous);
            top = previous;
        }
        if used > rows && top != cursor.row {
            top = self.next(top).unwrap_or(top);
        }
        top
    }

    fn fill(&self, top: usize, height: usize) -> usize {
        let mut rows = 0;
        let mut row = Some(top);
        while let Some(current) = row {
            rows += self.height_of(current);
            if rows >= height {
                return top;
            }
            row = self.next(current);
        }
        let mut top = top;
        while let Some(previous) = self.previous(top) {
            let extra = self.height_of(previous);
            if rows + extra > height {
                break;
            }
            rows += extra;
            top = previous;
        }
        top
    }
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

    pub fn width(&self) -> usize {
        self.width.get()
    }

    pub fn resize(&self, height: usize, width: usize) {
        self.height.set(height);
        self.width.set(width);
    }

    pub fn set_top(&self, top: usize, buffer: &Buffer) {
        self.top.set(top.min(buffer.last_row()));
    }

    pub fn scroll_into_view(&self, layout: &Layout, cursor: Pos) {
        let buffer = layout.buffer;
        let cursor = Pos::new(layout.folds.visible_row(cursor.row), cursor.col);
        let height = self.height.get();
        if height > 0 {
            let margin = SCROLL_OFF.min(height.saturating_sub(1) / 2);
            let top = layout
                .folds
                .visible_row(self.top.get().min(buffer.last_row()));
            let top = if cursor.row < top {
                layout.back(cursor, margin)
            } else {
                match layout.distance(top, cursor, height) {
                    Some(rows) if rows < margin && top > 0 => layout.back(cursor, margin),
                    Some(rows) if rows + margin < height => top,
                    _ => layout.back(cursor, height.saturating_sub(1 + margin)),
                }
            };
            self.top.set(layout.fill(top, height));
        }
        let width = self.width.get();
        if layout.wrap.is_some() {
            self.left.set(0);
        } else if width > 1 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::editor::fold::FoldCommand;

    #[test]
    fn breaks_long_lines_by_display_width() {
        assert_eq!(breaks("abcdefgh", 3), vec![0, 3, 6]);
        assert_eq!(breaks("", 3), vec![0]);
        assert_eq!(breaks("ab界c", 3), vec![0, 2]);
    }

    #[test]
    fn keeps_a_wrapped_cursor_on_screen() {
        let text = format!("{}\n{}", "x".repeat(50), "y\n".repeat(20));
        let buffer = Buffer::from_text(&text);
        let folds = Folds::default();
        let layout = Layout {
            buffer: &buffer,
            folds: &folds,
            wrap: Some(10),
        };
        assert_eq!(layout.height_of(0), 5);
        assert_eq!(layout.segment_of(Pos::new(0, 34)), 3);
        let view = View::default();
        view.resize(6, 10);
        view.scroll_into_view(&layout, Pos::new(3, 0));
        assert_eq!(view.top(), 1);
        view.scroll_into_view(&layout, Pos::new(0, 45));
        assert_eq!(view.top(), 0);
    }

    #[test]
    fn closed_folds_take_one_row() {
        let buffer = Buffer::from_text("{\n  \"a\": [\n    1,\n    2\n  ]\n}\n");
        let mut folds = Folds::default();
        folds.refresh(&buffer);
        folds.apply(FoldCommand::Close, 1).unwrap();
        let layout = Layout {
            buffer: &buffer,
            folds: &folds,
            wrap: Some(80),
        };
        assert_eq!(layout.next(1), Some(5));
        assert_eq!(layout.previous(5), Some(1));
        assert_eq!(layout.height_of(1), 1);
    }
}
