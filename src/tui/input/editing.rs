use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::tui::app::App;

fn is_window_key(key: &KeyEvent) -> bool {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    matches!(key.code, KeyCode::Tab | KeyCode::BackTab)
        || (ctrl && matches!(key.code, KeyCode::Char('h' | 'j' | 'k' | 'l')))
}

impl App {
    pub(super) fn editor_key(&mut self, key: KeyEvent) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if editor.is_idle() && is_window_key(&key) {
            self.normal_key(&key);
            return;
        }
        let event = editor.handle(key, &mut self.clipboard);
        self.editor_event(event);
    }
}
