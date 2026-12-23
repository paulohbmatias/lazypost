use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::buffer::Pos;
use super::register::Host;
use super::Editor;

fn content_column(line: &str) -> usize {
    let chars: Vec<char> = line.chars().collect();
    let mut column = 0;
    while let Some(c) = chars.get(column) {
        let is_dash = *c == '-' && chars.get(column + 1) == Some(&' ');
        if !is_dash && *c != ' ' {
            break;
        }
        column += 1;
    }
    column
}

impl Editor {
    fn press(&mut self, code: KeyCode, host: &mut dyn Host) {
        self.handle(KeyEvent::new(code, KeyModifiers::NONE), host);
    }

    pub fn complete(
        &mut self,
        start: usize,
        end: usize,
        text: &str,
        caret: char,
        host: &mut dyn Host,
    ) {
        let base = content_column(self.buffer.line(self.cursor.row));
        for _ in self.cursor.col..end {
            self.press(KeyCode::Delete, host);
        }
        while self.cursor.col > start {
            self.press(KeyCode::Backspace, host);
        }
        let mut rest = None;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == caret {
                rest = Some(self.cursor);
            } else if c == '\n' {
                self.press(KeyCode::Enter, host);
                let mut column = base;
                while chars.next_if_eq(&' ').is_some() {
                    column += 1;
                }
                while self.cursor.col > column {
                    self.press(KeyCode::Backspace, host);
                }
                while self.cursor.col < column {
                    self.press(KeyCode::Char(' '), host);
                }
            } else {
                self.press(KeyCode::Char(c), host);
            }
        }
        if let Some(Pos { row, col }) = rest {
            while self.cursor.row > row {
                self.press(KeyCode::Up, host);
            }
            while self.cursor.col > col {
                self.press(KeyCode::Left, host);
            }
            while self.cursor.col < col {
                self.press(KeyCode::Right, host);
            }
        }
    }
}
