mod help;
mod picker;
mod runner;
mod value;
mod variables;
mod which_key;

use ratatui::layout::Rect;
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::mode::Overlay;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    match &app.overlay {
        Some(Overlay::Help { scroll }) => help::render(frame, area, *scroll),
        Some(Overlay::Variables { cursor }) => variables::render(frame, area, app, *cursor),
        Some(Overlay::Picker(picker)) => picker::render(frame, area, picker),
        Some(Overlay::Runner) => runner::render(frame, area, app),
        Some(Overlay::Value(view)) => value::render(frame, area, app, view),
        None => {}
    }
    if let Some(prefix) = app.keys.pending {
        which_key::render(frame, area, prefix);
    }
}
