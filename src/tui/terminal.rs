use std::io::stdout;
use std::time::Duration;

use anyhow::Result;
use ratatui::crossterm::cursor::SetCursorStyle;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEvent,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::DefaultTerminal;

use super::app::App;
use super::input::CursorShape;
use super::{external, render};

const FRAME_INTERVAL: Duration = Duration::from_millis(80);
const MAX_BATCH: usize = 4096;

pub fn run(app: &mut App) -> Result<()> {
    let mut terminal = ratatui::init();
    let _ = execute!(stdout(), EnableBracketedPaste);
    let result = event_loop(&mut terminal, app);
    let _ = execute!(
        stdout(),
        DisableBracketedPaste,
        SetCursorStyle::DefaultUserShape
    );
    ratatui::restore();
    result
}

fn apply_cursor_shape(shape: CursorShape) {
    let style = match shape {
        CursorShape::Default => SetCursorStyle::DefaultUserShape,
        CursorShape::Block => SetCursorStyle::SteadyBlock,
        CursorShape::Bar => SetCursorStyle::SteadyBar,
    };
    let _ = execute!(stdout(), style);
}

fn read_batch() -> Result<Vec<Event>> {
    let mut events = vec![event::read()?];
    while events.len() < MAX_BATCH && event::poll(Duration::ZERO)? {
        events.push(event::read()?);
    }
    Ok(events)
}

fn dispatch(app: &mut App, events: Vec<Event>) {
    let mut keys: Vec<KeyEvent> = Vec::new();
    for event in events {
        match event {
            Event::Key(key) => keys.push(key),
            Event::Paste(text) => {
                app.handle_keys(std::mem::take(&mut keys));
                app.handle_paste(&text);
            }
            _ => {}
        }
    }
    app.handle_keys(keys);
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    let mut shape = CursorShape::Default;
    let neovim = external::Neovim::detect();
    while !app.should_quit {
        terminal.draw(|frame| render::draw(frame, app))?;
        if app.cursor_shape() != shape {
            shape = app.cursor_shape();
            apply_cursor_shape(shape);
        }
        if event::poll(FRAME_INTERVAL)? {
            dispatch(app, read_batch()?);
        }
        app.process_worker_events();
        app.tick();
        if let Some(path) = app.pending_edit.take() {
            if let Some(neovim) = &neovim {
                match neovim.open(&path) {
                    Ok(()) => app.notify(format!(
                        "opened {} in Neovim",
                        app.workspace.relative(&path)
                    )),
                    Err(error) => app.fail(error),
                }
                continue;
            }
            let outcome = suspend(terminal, || external::open(&path))?;
            if let Err(error) = outcome {
                app.fail(error);
            }
            shape = CursorShape::Default;
            app.reload(false);
        }
    }
    Ok(())
}

fn suspend<T>(terminal: &mut DefaultTerminal, action: impl FnOnce() -> T) -> Result<T> {
    let _ = execute!(
        stdout(),
        DisableBracketedPaste,
        SetCursorStyle::DefaultUserShape
    );
    disable_raw_mode()?;
    execute!(stdout(), LeaveAlternateScreen)?;
    let result = action();
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen)?;
    let _ = execute!(stdout(), EnableBracketedPaste);
    terminal.clear()?;
    Ok(result)
}
