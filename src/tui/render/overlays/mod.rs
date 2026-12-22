mod help;
mod menu;
mod picker;
mod prompt;
mod runner;
mod value;
mod variables;
mod which_key;

use ratatui::layout::Rect;
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::mode::{Mode, Overlay};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    if app.overlay.is_some() || matches!(app.mode, Mode::Prompt(_)) {
        app.hits.add(area, Target::Outside);
    }
    match &app.overlay {
        Some(Overlay::Help { scroll }) => help::render(frame, area, app, *scroll),
        Some(Overlay::Variables { cursor }) => variables::render(frame, area, app, *cursor),
        Some(Overlay::Picker(picker)) => picker::render(frame, area, app, picker),
        Some(Overlay::Runner) => runner::render(frame, area, app),
        Some(Overlay::Menu(menu)) => menu::render(frame, area, app, menu),
        Some(Overlay::Value(view)) => value::render(frame, area, app, view),
        None => {}
    }
    if let Some(prefix) = app.keys.pending {
        which_key::render(frame, area, app, prefix);
    }
    if let Mode::Prompt(prompt) = &app.mode {
        prompt::render(frame, area, app, prompt);
    }
}
