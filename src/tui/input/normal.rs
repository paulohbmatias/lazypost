use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::keymap::{prefix_keymap, Keymap, EXPLORER, GLOBAL, VIEWER};
use crate::tui::actions::Action;
use crate::tui::app::App;
use crate::tui::pane::Focus;

impl App {
    pub(super) fn normal_key(&mut self, key: &KeyEvent) {
        if let Some(prefix) = self.keys.pending.take() {
            let count = self.keys.take_count();
            if let Some(action) = prefix_keymap(prefix).and_then(|keymap| keymap.find(key)) {
                self.perform(action, count);
            }
            return;
        }
        if let Some(digit) = digit(key) {
            if self.keys.accepts_digit(digit) {
                self.keys.push_digit(digit);
                return;
            }
        }
        let count = self.keys.take_count();
        if let Some(action) = self.lookup(key) {
            self.perform(action, count);
        }
    }

    fn lookup(&self, key: &KeyEvent) -> Option<Action> {
        let context: &Keymap = if self.focus == Focus::Tree {
            &EXPLORER
        } else {
            &VIEWER
        };
        context.find(key).or_else(|| GLOBAL.find(key))
    }
}

fn digit(key: &KeyEvent) -> Option<usize> {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return None;
    }
    match key.code {
        KeyCode::Char(c) => c.to_digit(10).map(|d| d as usize),
        _ => None,
    }
}
