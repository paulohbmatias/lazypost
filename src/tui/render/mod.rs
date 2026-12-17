mod editor;
mod explorer;
pub mod frame;
pub mod layout;
mod overlays;
mod panes;
mod statusline;
mod viewer;

use ratatui::Frame;

use crate::tui::app::App;
use layout::Areas;

pub fn draw(frame: &mut Frame, app: &App) {
    let areas = Areas::compute(frame.area(), app.show_explorer);
    if let Some(area) = areas.explorer {
        explorer::render(frame, area, app);
    }
    panes::render_request(frame, areas.request, app);
    panes::render_response(frame, areas.response, app);
    statusline::render_status(frame, areas.status, app);
    statusline::render_command_line(frame, areas.command, app);
    overlays::render(frame, frame.area(), app);
}
