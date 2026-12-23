pub mod buffer;
mod completion;
mod editor;
mod explorer;
pub mod frame;
mod header;
pub mod layout;
mod overlays;
mod panes;
mod statusline;
mod strip;

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Block;
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::theme::palette;
use layout::Areas;

pub fn draw(frame: &mut Frame, app: &App) {
    frame.render_widget(
        Block::new().style(Style::new().bg(palette().base).fg(palette().text)),
        frame.area(),
    );
    app.hits.clear();
    app.assist.anchor(None);
    let areas = Areas::compute(frame.area(), app.show_explorer, &app.sizes);
    header::render(frame, areas.header, app);
    header::render_tabs(frame, areas.tabs, app);
    if let Some(area) = areas.explorer {
        explorer::render(frame, area, app);
    }
    panes::render_request(frame, areas.request, app);
    panes::render_response(frame, areas.response, app);
    register_edges(app, &areas);
    statusline::render_status(frame, areas.status, app);
    statusline::render_command_line(frame, areas.command, app);
    overlays::render(frame, frame.area(), app);
    completion::render(frame, frame.area(), app);
}

fn register_edges(app: &App, areas: &Areas) {
    if let Some(explorer) = areas.explorer {
        let edge = Rect {
            x: explorer.right() - 1,
            width: 2,
            ..explorer
        };
        app.hits.add(edge, Target::ExplorerEdge);
    }
    let edge = Rect {
        y: areas.request.bottom().saturating_sub(1),
        height: 1,
        ..areas.request
    };
    app.hits.add(edge, Target::SplitEdge);
}
