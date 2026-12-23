use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::held::{Held, Progress};
use crate::tui::app::App;
use crate::tui::mode::{Mode, Overlay, Prompt};

const ALT_GR: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::ALT);
const FEWEST_KEYS: usize = 3;
const SHORTEST_IMPORT: usize = 8;
const FASTEST_TYPING: Duration = Duration::from_millis(25);
const STRAGGLER_WAIT: Duration = Duration::from_millis(120);
const UNFINISHED_WAIT: Duration = Duration::from_millis(500);

fn without_alt_gr(mut key: KeyEvent) -> KeyEvent {
    let is_symbol = matches!(key.code, KeyCode::Char(c) if !c.is_ascii_alphanumeric());
    if is_symbol && key.modifiers.contains(ALT_GR) {
        key.modifiers.remove(ALT_GR);
    }
    key
}

fn presses(keys: &[KeyEvent]) -> Vec<KeyEvent> {
    keys.iter()
        .filter(|key| key.kind != KeyEventKind::Release)
        .map(|key| without_alt_gr(*key))
        .collect()
}

fn char_of(key: &KeyEvent) -> Option<char> {
    match key.code {
        KeyCode::Char(c) if !key.modifiers.intersects(ALT_GR) => Some(c),
        KeyCode::Enter => Some('\n'),
        KeyCode::Tab => Some('\t'),
        _ => None,
    }
}

pub(super) fn could_be_a_paste(typed: &[char]) -> bool {
    typed.len() >= FEWEST_KEYS && typed.iter().any(|c| *c != typed[0])
}

fn is_faster_than_typing(typed: &[char], span: Duration) -> bool {
    span < FASTEST_TYPING * u32::try_from(typed.len()).unwrap_or(u32::MAX)
}

impl App {
    pub fn handle_keys(&mut self, keys: &[KeyEvent], span: Duration) {
        let keys = presses(keys);
        for run in keys.chunk_by(|a, b| char_of(a).is_some() == char_of(b).is_some()) {
            let typed: Vec<char> = run.iter().filter_map(char_of).collect();
            if could_be_a_paste(&typed) {
                self.handle_text(run, &typed, span);
            } else {
                self.type_keys(run);
            }
        }
    }

    pub fn patience(&mut self, keys: &[KeyEvent], span: Duration) -> Duration {
        let keys = presses(keys);
        let last_run = keys.rsplit(|key| char_of(key).is_none()).next();
        let typed: Vec<char> = last_run.unwrap_or(&[]).iter().filter_map(char_of).collect();
        if !could_be_a_paste(&typed) {
            return Duration::ZERO;
        }
        let progress = self.held().map(|held| held.progress(&typed));
        match progress.unwrap_or(Progress::Unrelated) {
            Progress::Finished => Duration::ZERO,
            Progress::Unfinished => UNFINISHED_WAIT,
            Progress::MissingEnd => STRAGGLER_WAIT,
            Progress::Unrelated if is_faster_than_typing(&typed, span) => STRAGGLER_WAIT,
            Progress::Unrelated => Duration::ZERO,
        }
    }

    pub fn handle_paste(&mut self, text: &str) {
        self.ensure_settled();
        self.assist.close();
        self.keys.pending = None;
        match self.mode {
            Mode::Prompt(Prompt::ConfirmDelete(_)) => {}
            Mode::Command | Mode::Prompt(_) => self.line.insert_str(text),
            Mode::Search => {
                self.line.insert_str(text);
                self.search.query = self.line.text().to_string();
            }
            Mode::Normal if self.overlay.is_some() => self.paste_in_overlay(text),
            Mode::Normal if self.editor_has_focus() => self.editor_paste(text),
            Mode::Normal => self.import_text(text),
        }
        self.track_location();
    }

    fn handle_text(&mut self, keys: &[KeyEvent], typed: &[char], span: Duration) {
        let held = self.held();
        let mut from = 0;
        while let Some(found) = held.as_ref().and_then(|held| held.find_in(&typed[from..])) {
            self.type_keys(&keys[from..from + found.keys.start]);
            self.handle_paste(&found.text);
            from += found.keys.end;
        }
        let (keys, typed) = (&keys[from..], &typed[from..]);
        let text: String = typed.iter().collect();
        let arrived_at_once =
            || is_faster_than_typing(typed, span) || held.is_some_and(|held| held.has_piece(&text));
        if could_be_a_paste(typed) && self.takes_as_paste(&text) && arrived_at_once() {
            self.handle_paste(&text);
        } else {
            self.type_keys(keys);
        }
    }

    fn type_keys(&mut self, keys: &[KeyEvent]) {
        let is_answer = keys.len() == 1;
        for key in keys {
            if matches!(self.mode, Mode::Prompt(Prompt::ConfirmDelete(_))) && !is_answer {
                return;
            }
            self.handle_key(*key);
        }
    }

    fn held(&mut self) -> Option<Held> {
        self.clipboard.paste().ok().map(|text| Held::new(&text))
    }

    fn takes_as_paste(&self, text: &str) -> bool {
        let is_writing = match &self.mode {
            Mode::Command | Mode::Search => true,
            Mode::Prompt(prompt) => !matches!(prompt, Prompt::ConfirmDelete(_)),
            Mode::Normal => self.is_inserting() || matches!(self.overlay, Some(Overlay::Picker(_))),
        };
        if is_writing {
            text.contains('\n')
        } else {
            text.chars().count() >= SHORTEST_IMPORT
        }
    }
}
