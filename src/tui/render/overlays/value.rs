use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Clear;
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::highlight::json_line;
use crate::tui::mode::Mode;
use crate::tui::reader::ValueView;
use crate::tui::render::buffer::{self, BufferView};
use crate::tui::render::frame::popup_block;
use crate::tui::render::layout::centered;
use crate::tui::theme::{fg, palette};

const WIDTH_PERCENT: u16 = 80;
const HEIGHT_PERCENT: u16 = 70;

pub fn render(frame: &mut Frame, area: Rect, app: &App, view: &ValueView) {
    let popup = centered(area, WIDTH_PERCENT, HEIGHT_PERCENT);
    frame.render_widget(Clear, popup);
    let block = popup_block(&view.title).title_bottom(Line::styled(
        " y copies · v selects · q closes ",
        fg(palette().muted),
    ));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let json = serde_json::from_str::<serde_json::Value>(&view.editor.text()).is_ok();
    let lines = view.editor.lines();
    let line = |row: usize| {
        let text = lines[row].clone();
        if json {
            Line::from(json_line(&text))
        } else {
            Line::styled(text, fg(palette().text))
        }
    };
    buffer::render(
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
    );
}
