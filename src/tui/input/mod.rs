pub mod keymap;
mod line;
mod modes;
mod normal;
mod overlay;

use ratatui::crossterm::event::{KeyEvent, KeyEventKind};

pub use line::{LineEvent, LineInput};

use super::app::App;
use super::mode::Mode;

impl App {
    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        match self.mode.clone() {
            Mode::Command => self.command_key(&key),
            Mode::Search => self.search_key(&key),
            Mode::Prompt(prompt) => self.prompt_key(prompt, &key),
            Mode::Normal if self.overlay.is_some() => self.overlay_key(&key),
            Mode::Normal => {
                if self
                    .notice
                    .as_ref()
                    .is_some_and(|n| n.level == super::mode::NoticeLevel::Info)
                {
                    self.notice = None;
                }
                self.normal_key(&key);
            }
        }
    }
}
