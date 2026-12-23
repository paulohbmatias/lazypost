use std::io::stdout;
use std::time::{Duration, Instant};

use anyhow::Result;
use ratatui::crossterm::cursor::SetCursorStyle;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event, KeyEvent,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::DefaultTerminal;

use super::app::App;
use super::input::{CursorShape, Flood};
use super::{external, render};

const FRAME_INTERVAL: Duration = Duration::from_millis(80);
const STRAGGLER_WAIT: Duration = Duration::from_millis(40);
const MAX_BATCH: usize = 4096;

struct Batch {
    events: Vec<Event>,
    span: Duration,
}

impl Batch {
    fn read(quiet_since: Instant) -> Result<Batch> {
        let mut events = Vec::new();
        let mut flood = Flood::default();
        loop {
            let event = event::read()?;
            let span = quiet_since.elapsed();
            let is_pasting = match &event {
                Event::Key(key) => {
                    flood.add(key);
                    flood.is_faster_than_typing(span)
                }
                _ => false,
            };
            events.push(event);
            let is_over = if is_pasting {
                !event::poll(STRAGGLER_WAIT)?
            } else {
                events.len() >= MAX_BATCH || !event::poll(Duration::ZERO)?
            };
            if is_over {
                return Ok(Batch { events, span });
            }
        }
    }
}

fn release_mouse_on_panic() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        capture_mouse(false);
        previous(info);
    }));
}

fn capture_mouse(enabled: bool) {
    let _ = if enabled {
        execute!(stdout(), EnableMouseCapture)
    } else {
        execute!(stdout(), DisableMouseCapture)
    };
}

pub fn run(app: &mut App) -> Result<()> {
    let mut terminal = ratatui::init();
    release_mouse_on_panic();
    let _ = execute!(stdout(), EnableBracketedPaste);
    let result = event_loop(&mut terminal, app);
    capture_mouse(false);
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

fn dispatch(app: &mut App, batch: Batch) {
    let span = batch.span;
    let mut keys: Vec<KeyEvent> = Vec::new();
    for event in batch.events {
        match event {
            Event::Key(key) => keys.push(key),
            Event::Paste(text) => {
                app.handle_keys(std::mem::take(&mut keys), span);
                app.handle_paste(&text);
            }
            Event::Mouse(mouse) => {
                app.handle_keys(std::mem::take(&mut keys), span);
                app.handle_mouse(mouse);
            }
            _ => {}
        }
    }
    app.handle_keys(keys, span);
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    let mut shape = CursorShape::Default;
    let mut mouse = false;
    let mut quiet_since = Instant::now();
    let neovim = external::Neovim::detect();
    while !app.should_quit {
        if app.mouse != mouse {
            mouse = app.mouse;
            capture_mouse(mouse);
        }
        terminal.draw(|frame| render::draw(frame, app))?;
        if app.cursor_shape() != shape {
            shape = app.cursor_shape();
            apply_cursor_shape(shape);
        }
        if event::poll(FRAME_INTERVAL)? {
            let batch = Batch::read(quiet_since)?;
            quiet_since = Instant::now();
            dispatch(app, batch);
        } else {
            quiet_since = Instant::now();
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
            capture_mouse(false);
            mouse = false;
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
