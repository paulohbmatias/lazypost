use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::LineEvent;
use crate::tui::app::App;
use crate::tui::menu::Menu;
use crate::tui::mode::Overlay;
use crate::tui::pane::Focus;
use crate::vars::{ResolvedVar, Scope};

enum Nav {
    Down,
    Up,
    Close,
    Other,
}

fn nav(key: &KeyEvent) -> Nav {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Down | KeyCode::Char('j') if !ctrl => Nav::Down,
        KeyCode::Up | KeyCode::Char('k') if !ctrl => Nav::Up,
        KeyCode::Char('n') | KeyCode::Char('j') if ctrl => Nav::Down,
        KeyCode::Char('p') | KeyCode::Char('k') if ctrl => Nav::Up,
        KeyCode::Esc | KeyCode::Char('q') => Nav::Close,
        _ => Nav::Other,
    }
}

impl App {
    pub(super) fn overlay_key(&mut self, key: &KeyEvent) {
        let Some(overlay) = self.overlay.take() else {
            return;
        };
        self.overlay = match overlay {
            Overlay::Help { scroll } => help_key(scroll, key),
            Overlay::Variables { cursor } => self.variables_key(cursor, key),
            Overlay::Picker(picker) => self.picker_key(picker, key),
            Overlay::Runner => self.runner_key(key),
            Overlay::Menu(menu) => self.menu_key(menu, key),
            Overlay::Value(view) => self.value_key(view, key),
        };
    }

    pub(super) fn paste_in_overlay(&mut self, text: &str) {
        self.overlay = match self.overlay.take() {
            Some(Overlay::Picker(mut picker)) => {
                picker.query.insert_str(text);
                picker.refilter();
                self.preview_theme(&picker);
                Some(Overlay::Picker(picker))
            }
            other => other,
        };
    }

    fn remove_variable(&mut self, entry: &ResolvedVar) {
        let Some(scope) = Scope::stored_in(&entry.source) else {
            return self.fail(format!(
                "{} comes from {}, edit that file instead",
                entry.name, entry.source
            ));
        };
        let env = self.state.env.clone();
        self.state.remove(scope, env.as_deref(), &entry.name);
        self.save_state();
        self.notify(format!("{} removed", entry.name));
    }

    fn variables_key(&mut self, cursor: usize, key: &KeyEvent) -> Option<Overlay> {
        let entries = self.vars_for(self.selected.as_deref()).entries();
        let last = entries.len().saturating_sub(1);
        let cursor = match nav(key) {
            Nav::Close => return None,
            Nav::Down => (cursor + 1).min(last),
            Nav::Up => cursor.saturating_sub(1),
            Nav::Other => {
                let entry = entries.get(cursor);
                match key.code {
                    KeyCode::Char('d') | KeyCode::Char('x') => {
                        if let Some(entry) = entry {
                            self.remove_variable(entry);
                        }
                    }
                    KeyCode::Char('y') => {
                        if let Some(entry) = entry {
                            let value = self
                                .vars_for(self.selected.as_deref())
                                .find(&entry.name)
                                .map_or(entry.value.clone(), |variable| variable.value);
                            let _ = self.clipboard.copy(value);
                            self.notify(format!("copied {}", entry.name));
                        }
                    }
                    KeyCode::Char('K') | KeyCode::Enter => {
                        match entry.map(|entry| self.variable_view(&entry.name)) {
                            Some(Ok(mut view)) => {
                                view.variables_cursor = Some(cursor);
                                return Some(Overlay::Value(Box::new(view)));
                            }
                            Some(Err(message)) => self.fail(message),
                            None => {}
                        }
                    }
                    KeyCode::Char('?') => return Some(Overlay::Help { scroll: 0 }),
                    _ => {}
                }
                cursor.min(last)
            }
        };
        Some(Overlay::Variables { cursor })
    }

    fn picker_key(
        &mut self,
        mut picker: crate::tui::picker::Picker,
        key: &KeyEvent,
    ) -> Option<Overlay> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Down | KeyCode::Tab => picker.move_by(1),
            KeyCode::Up | KeyCode::BackTab => picker.move_by(-1),
            KeyCode::Char('n') | KeyCode::Char('j') if ctrl => picker.move_by(1),
            KeyCode::Char('p') | KeyCode::Char('k') if ctrl => picker.move_by(-1),
            _ => match picker.query.handle(key) {
                LineEvent::Submit(_) => {
                    let choice = picker.selected().map(|item| item.value.clone());
                    if let Some(value) = choice {
                        self.choose(picker.kind, value);
                    }
                    return self.overlay.take();
                }
                LineEvent::Cancel => {
                    self.cancel_theme_preview();
                    return None;
                }
                LineEvent::Changed => picker.refilter(),
                LineEvent::Ignored => {}
            },
        }
        self.preview_theme(&picker);
        Some(Overlay::Picker(picker))
    }

    fn menu_key(&mut self, mut menu: Menu, key: &KeyEvent) -> Option<Overlay> {
        match nav(key) {
            Nav::Close => return None,
            Nav::Down => menu.move_by(1),
            Nav::Up => menu.move_by(-1),
            Nav::Other => {
                if matches!(
                    key.code,
                    KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right
                ) {
                    if let Some(action) = menu.selected() {
                        self.perform(action, 1);
                        return self.overlay.take();
                    }
                }
            }
        }
        Some(Overlay::Menu(menu))
    }

    fn runner_key(&mut self, key: &KeyEvent) -> Option<Overlay> {
        let runner = self.runner.as_mut()?;
        match nav(key) {
            Nav::Close => return None,
            Nav::Down => runner.move_by(1),
            Nav::Up => runner.move_by(-1),
            Nav::Other => match key.code {
                KeyCode::Char('x') => {
                    runner.cancel();
                    self.notify("run cancelled");
                }
                KeyCode::Char('G') => runner.move_by(isize::MAX / 2),
                KeyCode::Char('g') => runner.move_by(isize::MIN / 2),
                KeyCode::Enter => {
                    let path = runner
                        .items
                        .get(runner.cursor)
                        .map(|item| item.path.clone());
                    if let Some(path) = path {
                        self.focus = Focus::Tree;
                        self.select(&path);
                        self.focus = Focus::Response;
                        self.detail_focus = Focus::Response;
                    }
                    return None;
                }
                KeyCode::Char('r') => {
                    self.overlay = None;
                    self.run_again();
                    return self.overlay.take();
                }
                _ => {}
            },
        }
        Some(Overlay::Runner)
    }
}

fn help_key(scroll: usize, key: &KeyEvent) -> Option<Overlay> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let scroll = match (key.code, ctrl) {
        (KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('?'), _) => return None,
        (KeyCode::Char('j') | KeyCode::Down, false) => scroll + 1,
        (KeyCode::Char('k') | KeyCode::Up, false) => scroll.saturating_sub(1),
        (KeyCode::Char('d'), true) | (KeyCode::PageDown, _) => scroll + 10,
        (KeyCode::Char('u'), true) | (KeyCode::PageUp, _) => scroll.saturating_sub(10),
        (KeyCode::Char('g'), false) => 0,
        (KeyCode::Char('G'), false) => usize::MAX / 2,
        _ => scroll,
    };
    Some(Overlay::Help { scroll })
}
