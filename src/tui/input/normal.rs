use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::keymap::{prefix_keymap, Keymap, EXPLORER, GLOBAL, VIEWER};
use crate::tui::actions::Action;
use crate::tui::app::App;
use crate::tui::pane::Focus;

impl App {
    pub(crate) fn normal_key(&mut self, key: &KeyEvent) -> bool {
        if let Some(prefix) = self.keys.pending.take() {
            let count = self.keys.take_count();
            let action = prefix_keymap(prefix).and_then(|keymap| keymap.find(key));
            if let Some(action) = action {
                self.perform(action, count);
            }
            return action.is_some();
        }
        if let Some(digit) = digit(key) {
            if self.keys.accepts_digit(digit) {
                self.keys.push_digit(digit);
                return true;
            }
        }
        let count = self.keys.take_count();
        let action = self.lookup(key);
        if let Some(action) = action {
            self.perform(action, count);
        }
        action.is_some()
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
