pub mod buffer;
mod editor;
mod explorer;
pub mod frame;
mod header;
pub mod layout;
mod overlays;
mod panes;
mod statusline;

use ratatui::style::Style;
use ratatui::widgets::Block;
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::theme::palette;
use layout::Areas;

pub fn draw(frame: &mut Frame, app: &App) {
    frame.render_widget(
        Block::new().style(Style::new().bg(palette().base).fg(palette().text)),
        frame.area(),
    );
    let areas = Areas::compute(frame.area(), app.show_explorer);
    header::render(frame, areas.header, app);
    if let Some(area) = areas.explorer {
        explorer::render(frame, area, app);
    }
    panes::render_request(frame, areas.request, app);
    panes::render_response(frame, areas.response, app);
    statusline::render_status(frame, areas.status, app);
    statusline::render_command_line(frame, areas.command, app);
    overlays::render(frame, frame.area(), app);
}
