use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::command::ctrl;
use super::register::{Host, Step};
use super::{Editor, Event};

const MAX_NESTING: usize = 20;

pub struct Recording {
    pub name: char,
    pub steps: Vec<Step>,
}

pub fn key_name(key: &KeyEvent) -> String {
    match key.code {
        KeyCode::Char(c) if ctrl(key) => format!("<C-{c}>"),
        KeyCode::Char('<') => "<lt>".into(),
        KeyCode::Char(c) => c.to_string(),
        KeyCode::Enter => "<CR>".into(),
        KeyCode::Backspace => "<BS>".into(),
        other => format!("<{other}>"),
    }
}

impl Editor {
    pub fn recording_macro(&self) -> Option<char> {
        self.macro_recording
            .as_ref()
            .map(|recording| recording.name)
    }

    pub(super) fn record(&mut self, step: Step) {
        if self.playing > 0 {
            return;
        }
        if let Some(recording) = self.macro_recording.as_mut() {
            recording.steps.push(step);
        }
    }

    pub(super) fn forget_recorded(&mut self, keys: usize) {
        if self.playing > 0 {
            return;
        }
        if let Some(recording) = self.macro_recording.as_mut() {
            let kept = recording.steps.len().saturating_sub(keys);
            recording.steps.truncate(kept);
        }
    }

    pub(super) fn start_recording(&mut self, name: char) {
        self.macro_recording = Some(Recording {
            name,
            steps: Vec::new(),
        });
    }

    pub(super) fn stop_recording(&mut self, host: &mut dyn Host) -> Event {
        self.forget_recorded(1);
        let Some(recording) = self.macro_recording.take() else {
            return Event::None;
        };
        let name = recording.name.to_ascii_lowercase();
        host.registers().set_macro(recording.name, recording.steps);
        Event::Message(format!("macro recorded: play it with @{name}"))
    }

    pub(super) fn play_macro(&mut self, name: char, count: usize, host: &mut dyn Host) -> Event {
        let Some(steps) = host.registers().start_macro(name) else {
            return Event::Message(match name {
                '@' => "no macro played yet".into(),
                name => format!("no macro in {name}"),
            });
        };
        if self.playing >= MAX_NESTING {
            self.failed = true;
            return Event::Message("macro stopped: it calls itself too many times".into());
        }
        let start = self.snapshot();
        let undo_depth = self.history.depth();
        self.change_start = None;
        self.playing += 1;
        self.failed = false;
        let event = self.play(&steps, count, host);
        self.playing -= 1;
        if self.is_idle() {
            self.change_start = None;
        }
        self.history.merge_since(undo_depth, start, &self.buffer);
        event
    }

    fn play(&mut self, steps: &[Step], count: usize, host: &mut dyn Host) -> Event {
        for _ in 0..count {
            for step in steps {
                let event = match step {
                    Step::Key(key) => self.handle(*key, host),
                    Step::Search { query, forward } => self.search(query, *forward),
                    Step::Substitute(command) => match self.substitute(command) {
                        Some(Err(error)) => {
                            self.failed = true;
                            Event::Message(error)
                        }
                        _ => Event::None,
                    },
                };
                if self.failed || !matches!(event, Event::None | Event::Message(_)) {
                    return event;
                }
            }
        }
        Event::None
    }
}
