use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Clear;
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::editor::column_of;
use crate::tui::highlight::json_line;
use crate::tui::hits::{Surface, Target};
use crate::tui::mode::Mode;
use crate::tui::reader::ValueView;
use crate::tui::render::buffer::{self, BufferView};
use crate::tui::render::frame::popup_block;
use crate::tui::render::layout::{centered, sized};
use crate::tui::theme::{fg, palette};

const WIDTH_PERCENT: u16 = 80;
const HEIGHT_PERCENT: u16 = 70;
const FRAME_WIDTH: usize = 9;
const FRAME_HEIGHT: usize = 2;
const HINTS: &str = " y copies · v selects · q closes ";

fn fitted(area: Rect, view: &ValueView) -> Rect {
    let largest = centered(area, WIDTH_PERCENT, HEIGHT_PERCENT);
    let widths = || {
        view.editor
            .lines()
            .iter()
            .map(|line| column_of(line, usize::MAX))
    };
    let labels = column_of(&view.title, usize::MAX).max(column_of(HINTS, usize::MAX));
    let gutter = view
        .editor
        .lines()
        .len()
        .to_string()
        .len()
        .saturating_sub(3);
    let frame = FRAME_WIDTH + gutter;
    let width = (widths().max().unwrap_or(0).max(labels) + frame).min(largest.width.into());
    let columns = width.saturating_sub(frame).max(1);
    let rows: usize = widths().map(|cells| cells.div_ceil(columns).max(1)).sum();
    let height = (rows + FRAME_HEIGHT).min(largest.height.into());
    sized(area, width as u16, height as u16)
}

fn diff_line(text: String) -> Line<'static> {
    let color = match text.chars().next() {
        Some('+') => palette().green,
        Some('-') => palette().red,
        Some('@') => palette().magenta,
        _ => palette().subtle,
    };
    Line::styled(text, fg(color))
}

pub fn render(frame: &mut Frame, area: Rect, app: &App, view: &ValueView) {
    let popup = fitted(area, view);
    frame.render_widget(Clear, popup);
    app.hits.add(popup, Target::Popup);
    let block = popup_block(&view.title).title_bottom(Line::styled(HINTS, fg(palette().muted)));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let json =
        !view.is_diff && serde_json::from_str::<serde_json::Value>(&view.editor.text()).is_ok();
    let lines = view.editor.lines();
    let line = |row: usize| {
        let text = lines[row].clone();
        if view.is_diff {
            diff_line(text)
        } else if json {
            Line::from(json_line(&text))
        } else {
            Line::styled(text, fg(palette().text))
        }
    };
    let text = buffer::render(
        frame,
        BufferView {
            area: popup,
            inner,
            focused: true,
            show_cursor: app.mode == Mode::Normal,
            search: "",
            line: &line,
        },
        &view.editor,
    )
    .text;
    app.hits.add(text, Target::Text(Surface::Value));
}
