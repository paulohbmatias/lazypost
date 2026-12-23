use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;
use unicode_width::UnicodeWidthChar;

use super::frame::scrollbar;
use crate::tui::editor::{column_of, Editor, Jump, Selection};
use crate::tui::highlight::{mark_search, paint};
use crate::tui::theme::{bold, fg, palette};

const MIN_GUTTER: usize = 3;

pub struct BufferView<'a> {
    pub area: Rect,
    pub inner: Rect,
    pub focused: bool,
    pub show_cursor: bool,
    pub search: &'a str,
    pub line: &'a dyn Fn(usize) -> Line<'static>,
}

fn byte_offset(text: &str, col: usize) -> usize {
    text.char_indices()
        .nth(col)
        .map_or(text.len(), |(index, _)| index)
}

fn selected_columns(selection: &Selection, row: usize, len: usize) -> Option<(usize, usize)> {
    if row < selection.start.row || row > selection.end.row {
        return None;
    }
    if selection.linewise {
        return Some((0, len.max(1)));
    }
    let start = if row == selection.start.row {
        selection.start.col
    } else {
        0
    };
    let end = if row == selection.end.row {
        selection.end.col + 1
    } else {
        len + 1
    };
    Some((start, end.max(start + 1)))
}

pub fn slice_chars(line: &Line<'static>, start: usize, end: usize) -> Line<'static> {
    let mut spans = Vec::new();
    let mut offset = 0;
    for span in &line.spans {
        let count = span.content.chars().count();
        let (from, to) = (start.max(offset), end.min(offset + count));
        if from < to {
            let text: String = span
                .content
                .chars()
                .skip(from - offset)
                .take(to - from)
                .collect();
            spans.push(Span::styled(text, span.style));
        }
        offset += count;
        if offset >= end {
            break;
        }
    }
    Line::from(spans).style(line.style)
}

fn mark_jump(line: Line<'static>, text: &str, row: usize, jump: &Jump) -> Line<'static> {
    let everything = line.spans.iter().map(|s| s.content.len()).sum();
    let matched: Vec<(usize, usize)> = jump
        .matches_in(row)
        .map(|found| {
            let start = found.start.col;
            (
                byte_offset(text, start),
                byte_offset(text, start + found.len),
            )
        })
        .collect();
    let dimmed = paint(line, &[(0, everything)], fg(palette().muted));
    let mut line = paint(dimmed, &matched, bold(palette().accent));
    let style = Style::new()
        .bg(palette().magenta)
        .fg(palette().base)
        .add_modifier(Modifier::BOLD);
    for label in jump.matches_in(row).filter_map(|found| found.label) {
        let covered = text
            .chars()
            .nth(label.col)
            .and_then(|c| c.width())
            .unwrap_or(1)
            .max(1);
        let mut spans = slice_chars(&line, 0, label.col).spans;
        spans.push(Span::styled(format!("{:<covered$}", label.key), style));
        spans.extend(slice_chars(&line, label.col + 1, usize::MAX).spans);
        line.spans = spans;
    }
    line
}

fn decorate(
    view: &BufferView,
    editor: &Editor,
    row: usize,
    highlight: Option<&(Selection, Style)>,
) -> Line<'static> {
    let text = &editor.lines()[row];
    let mut line = (view.line)(row);
    let range = highlight.and_then(|(selection, style)| {
        selected_columns(selection, row, text.chars().count()).map(|range| (range, *style))
    });
    if let Some((range, style)) = range {
        let len = text.chars().count();
        if text.is_empty() || range.1 > len {
            line.spans.push(Span::raw(" "));
        }
        let padded: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        let end = if range.1 > len {
            padded.len()
        } else {
            byte_offset(text, range.1)
        };
        line = paint(line, &[(byte_offset(text, range.0), end)], style);
    }
    match editor.jump() {
        Some(jump) => mark_jump(line, text, row, jump),
        None => mark_search(line, view.search),
    }
}

pub struct Drawn {
    pub text: Rect,
    pub caret: Option<Position>,
}

pub fn render(frame: &mut Frame, view: BufferView, editor: &Editor) -> Drawn {
    let inner = view.inner;
    let lines = editor.lines();
    let gutter = lines.len().to_string().len().max(MIN_GUTTER) + 1;
    let width = usize::from(inner.width).saturating_sub(gutter);
    let height = usize::from(inner.height);
    editor.fit(height, width);
    let left = if editor.wraps() {
        0
    } else {
        editor.view().left() as u16
    };
    let cursor = editor.cursor();
    let selection = editor.selection();
    let highlight = selection
        .map(|selection| (selection, Style::new().bg(palette().visual)))
        .or_else(|| {
            let style = Style::new().bg(palette().green).fg(palette().base);
            editor.yanked().map(|yanked| (yanked, style))
        });
    let rows = editor.layout().screen_rows(editor.view().top(), height);
    let mut visible: Vec<usize> = rows.iter().filter(|r| r.first).map(|r| r.row).collect();
    visible.dedup();
    let cursor_index = visible.iter().position(|row| *row == cursor.row);
    let mut decorated: Option<(usize, Line<'static>)> = None;
    let mut cursor_at = None;

    for (offset, screen) in rows.iter().enumerate() {
        let y = inner.y + offset as u16;
        let is_cursor_row = screen.row == cursor.row;
        if screen.first {
            let index = visible.iter().position(|row| *row == screen.row);
            let number = match (is_cursor_row, index, cursor_index) {
                (true, _, _) => screen.row + 1,
                (false, Some(index), Some(at)) => index.abs_diff(at),
                _ => screen.row.abs_diff(cursor.row),
            };
            let (text, style) = if is_cursor_row {
                (
                    format!("{number:<w$} ", w = gutter - 1),
                    bold(palette().yellow),
                )
            } else {
                (
                    format!("{number:>w$} ", w = gutter - 1),
                    fg(palette().muted),
                )
            };
            frame.render_widget(
                Paragraph::new(Span::styled(text, style)),
                Rect::new(inner.x, y, gutter as u16, 1),
            );
        }
        let text_area = Rect::new(inner.x + gutter as u16, y, width as u16, 1);
        if is_cursor_row && selection.is_none() && view.focused {
            frame.render_widget(
                Block::new().style(Style::new().bg(palette().surface)),
                text_area,
            );
        }
        if decorated.as_ref().is_none_or(|(row, _)| *row != screen.row) {
            decorated = Some((
                screen.row,
                decorate(&view, editor, screen.row, highlight.as_ref()),
            ));
        }
        let full = &decorated.as_ref().expect("decorated row").1;
        let line = match screen.folded {
            Some(count) => {
                let mut line = full.clone();
                line.spans.push(Span::styled(
                    format!("  ··· {count} lines"),
                    fg(palette().muted),
                ));
                line
            }
            None if editor.wraps() => slice_chars(full, screen.start, screen.end + 1),
            None => full.clone(),
        };
        frame.render_widget(Paragraph::new(line).scroll((0, left)), text_area);

        let owns_cursor = is_cursor_row
            && (screen.folded.is_some()
                || (cursor.col >= screen.start
                    && (cursor.col < screen.end
                        || screen.end == lines[screen.row].chars().count())));
        if owns_cursor && cursor_at.is_none() {
            let text = &lines[screen.row];
            let column = if screen.folded.is_some() {
                0
            } else {
                column_of(text, cursor.col) - column_of(text, screen.start)
            };
            cursor_at = Some((column.saturating_sub(usize::from(left)), y));
        }
    }
    scrollbar(frame, view.area, lines.len(), editor.view().top(), height);

    let caret = cursor_at
        .filter(|_| view.show_cursor)
        .map(|(column, y)| (usize::from(inner.x) + gutter + column, y))
        .filter(|(x, _)| *x < usize::from(inner.right()))
        .map(|(x, y)| Position::new(x as u16, y));
    if let Some(caret) = caret {
        frame.set_cursor_position(caret);
    }

    Drawn {
        text: Rect {
            x: inner.x + gutter as u16,
            width: width as u16,
            ..inner
        },
        caret,
    }
}
