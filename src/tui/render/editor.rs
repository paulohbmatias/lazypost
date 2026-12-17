use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use super::frame::{pane_block, scrollbar};
use crate::tui::app::App;
use crate::tui::editor::{column_of, Editor, Selection};
use crate::tui::highlight::{mark_search, paint, yaml_document};
use crate::tui::mode::Mode;
use crate::tui::pane::Focus;
use crate::tui::theme::{bold, fg, palette};

const MIN_GUTTER: usize = 3;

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

fn status_title(editor: &Editor) -> Line<'static> {
    match editor.diagnostic() {
        Ok(()) => Line::styled(" ✓ valid ", fg(palette().green)),
        Err(error) => {
            let first = error.lines().next().unwrap_or_default().to_string();
            Line::styled(format!(" ✗ {first} "), fg(palette().red))
        }
    }
}

pub fn render(frame: &mut Frame, area: Rect, app: &App, editor: &Editor) {
    let focused = app.focus == Focus::Request;
    let modified = if editor.is_modified() { " [+]" } else { "" };
    let title = format!("Edit {}{modified}", app.workspace.relative(editor.path()));
    let block = pane_block(&title, focused).title_bottom(status_title(editor));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let lines = editor.lines();
    let gutter = lines.len().to_string().len().max(MIN_GUTTER) + 1;
    let width = usize::from(inner.width).saturating_sub(gutter);
    let height = usize::from(inner.height);
    editor.fit(height, width);
    let top = editor.view().top();
    let left = editor.view().left() as u16;
    let cursor = editor.cursor();
    let selection = editor.selection();

    let vars = app
        .workspace
        .requests
        .contains_key(editor.path())
        .then(|| app.vars_for(Some(editor.path())));
    let highlighted = yaml_document(&editor.text(), vars.as_ref());
    let query = editor
        .search_query()
        .filter(|_| !app.search.query.is_empty())
        .unwrap_or_default();

    for (offset, row) in (top..lines.len().min(top + height)).enumerate() {
        let y = inner.y + offset as u16;
        let is_cursor_row = row == cursor.row;
        let number = if is_cursor_row {
            row + 1
        } else {
            row.abs_diff(cursor.row)
        };
        let number_style = if is_cursor_row {
            bold(palette().yellow)
        } else {
            fg(palette().muted)
        };
        let gutter_text = if is_cursor_row {
            format!("{number:<w$} ", w = gutter - 1)
        } else {
            format!("{number:>w$} ", w = gutter - 1)
        };
        frame.render_widget(
            Paragraph::new(Span::styled(gutter_text, number_style)),
            Rect::new(inner.x, y, gutter as u16, 1),
        );

        let text_area = Rect::new(inner.x + gutter as u16, y, width as u16, 1);
        if is_cursor_row && selection.is_none() && focused {
            frame.render_widget(
                Block::new().style(Style::new().bg(palette().surface)),
                text_area,
            );
        }
        let mut line = highlighted.get(row).cloned().unwrap_or_default();
        if let Some(range) = selection
            .as_ref()
            .and_then(|s| selected_columns(s, row, lines[row].chars().count()))
        {
            let text = &lines[row];
            let bytes = (byte_offset(text, range.0), byte_offset(text, range.1));
            if lines[row].is_empty() || range.1 > lines[row].chars().count() {
                line.spans.push(Span::raw(" "));
            }
            let padded: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            let end = if range.1 > text.chars().count() {
                padded.len()
            } else {
                bytes.1
            };
            line = paint(line, &[(bytes.0, end)], Style::new().bg(palette().visual));
        }
        line = mark_search(line, query);
        frame.render_widget(Paragraph::new(line).scroll((0, left)), text_area);
    }
    scrollbar(frame, area, lines.len(), top, height);

    if focused && app.mode == Mode::Normal && app.overlay.is_none() {
        let column = column_of(&lines[cursor.row.min(lines.len() - 1)], cursor.col);
        let x = inner.x as usize + gutter + column.saturating_sub(left as usize);
        let y = inner.y as usize + cursor.row.saturating_sub(top);
        if x < usize::from(inner.right()) && y < usize::from(inner.bottom()) {
            frame.set_cursor_position(Position::new(x as u16, y as u16));
        }
    }
}
