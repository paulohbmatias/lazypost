use std::io::stdout;
use std::time::Duration;

use anyhow::Result;
use ratatui::crossterm::event::{self, Event};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::DefaultTerminal;

use super::app::App;
use super::{editor, render};

const FRAME_INTERVAL: Duration = Duration::from_millis(80);

pub fn run(app: &mut App) -> Result<()> {
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, app);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    while !app.should_quit {
        terminal.draw(|frame| render::draw(frame, app))?;
        if event::poll(FRAME_INTERVAL)? {
            if let Event::Key(key) = event::read()? {
                app.handle_key(key);
            }
        }
        app.process_worker_events();
        app.tick();
        if let Some(path) = app.pending_edit.take() {
            let outcome = suspend(terminal, || editor::open(&path))?;
            if let Err(error) = outcome {
                app.fail(error);
            }
            app.reload(false);
        }
    }
    Ok(())
}

fn suspend<T>(terminal: &mut DefaultTerminal, action: impl FnOnce() -> T) -> Result<T> {
    disable_raw_mode()?;
    execute!(stdout(), LeaveAlternateScreen)?;
    let result = action();
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen)?;
    terminal.clear()?;
    Ok(result)
}
