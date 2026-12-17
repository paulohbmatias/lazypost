use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::buffer::Pos;
use super::command::{ctrl, plain_char};
use super::normal::{next_indent, INDENT};
use super::{Editor, EditorMode, Event};

impl Editor {
    pub(super) fn insert_key(&mut self, key: KeyEvent) -> Event {
        let control = ctrl(&key);
        match key.code {
            KeyCode::Esc => self.leave_insert(),
            KeyCode::Char('c') | KeyCode::Char('[') if control => self.leave_insert(),
            KeyCode::Enter => self.newline(),
            KeyCode::Char('j') | KeyCode::Char('m') if control => self.newline(),
            KeyCode::Tab => self.type_text(INDENT),
            KeyCode::Backspace => self.backspace(),
            KeyCode::Char('h') if control => self.backspace(),
            KeyCode::Delete => self.delete_forward(),
            KeyCode::Char('w') if control => self.delete_word_before(),
            KeyCode::Char('u') if control => self.delete_line_before(),
            KeyCode::Left => self.cursor.col = self.cursor.col.saturating_sub(1),
            KeyCode::Right => {
                self.cursor.col = (self.cursor.col + 1).min(self.buffer.line_len(self.cursor.row))
            }
            KeyCode::Up | KeyCode::Down => {
                let row = if key.code == KeyCode::Up {
                    self.cursor.row.saturating_sub(1)
                } else {
                    (self.cursor.row + 1).min(self.buffer.last_row())
                };
                self.cursor = self.buffer.clamp(Pos::new(row, self.want_col), true);
                return Event::None;
            }
            KeyCode::Home => self.cursor.col = 0,
            KeyCode::End => self.cursor.col = self.buffer.line_len(self.cursor.row),
            _ => match plain_char(&key) {
                Some(ch) => self.type_text(&ch.to_string()),
                None => return Event::None,
            },
        }
        if self.mode == EditorMode::Insert {
            self.want_col = self.cursor.col;
        }
        Event::None
    }

    pub(super) fn leave_insert(&mut self) {
        if self.auto_indent_row.take() == Some(self.cursor.row)
            && self.buffer.line(self.cursor.row).trim().is_empty()
        {
            self.buffer.replace_line(self.cursor.row, String::new());
            self.cursor.col = 0;
        }
        self.mode = EditorMode::Normal;
        let col = self.cursor.col.saturating_sub(1);
        self.set_cursor(Pos::new(self.cursor.row, col));
    }

    fn type_text(&mut self, text: &str) {
        if self.auto_indent_row == Some(self.cursor.row) {
            self.auto_indent_row = None;
        }
        self.cursor = self.buffer.insert(self.cursor, text);
    }

    fn newline(&mut self) {
        let row = self.cursor.row;
        let before: String = self
            .buffer
            .line(row)
            .chars()
            .take(self.cursor.col)
            .collect();
        let indent = if before.trim().is_empty() {
            before.clone()
        } else {
            next_indent(&before)
        };
        let after_start = self.cursor;
        let rest: String = self
            .buffer
            .line(row)
            .chars()
            .skip(self.cursor.col)
            .collect();
        let trimmed_rest = rest.trim_start();
        let skip = rest.chars().count() - trimmed_rest.chars().count();
        self.buffer
            .delete(after_start, Pos::new(row, after_start.col + skip));
        if before.trim().is_empty() && self.auto_indent_row == Some(row) {
            self.buffer.replace_line(row, String::new());
            self.cursor = Pos::new(row, 0);
        }
        self.cursor = self.buffer.insert(self.cursor, &format!("\n{indent}"));
        self.auto_indent_row =
            (!indent.is_empty() && trimmed_rest.is_empty()).then_some(self.cursor.row);
    }

    fn backspace(&mut self) {
        let Pos { row, col } = self.cursor;
        if col == 0 {
            if row == 0 {
                return;
            }
            let prev_len = self.buffer.line_len(row - 1);
            self.buffer
                .delete(Pos::new(row - 1, prev_len), Pos::new(row, 0));
            self.cursor = Pos::new(row - 1, prev_len);
            return;
        }
        let before: String = self.buffer.line(row).chars().take(col).collect();
        let width = if before.chars().all(|c| c == ' ') {
            (col - 1) % INDENT.len() + 1
        } else {
            1
        };
        self.buffer.delete(Pos::new(row, col - width), self.cursor);
        self.cursor = Pos::new(row, col - width);
    }

    fn delete_forward(&mut self) {
        let Pos { row, col } = self.cursor;
        if col < self.buffer.line_len(row) {
            self.buffer.delete(self.cursor, Pos::new(row, col + 1));
        } else if row < self.buffer.last_row() {
            self.buffer.delete(self.cursor, Pos::new(row + 1, 0));
        }
    }

    fn delete_word_before(&mut self) {
        let Pos { row, col } = self.cursor;
        if col == 0 {
            return self.backspace();
        }
        let chars: Vec<char> = self.buffer.line(row).chars().take(col).collect();
        let mut start = col;
        while start > 0 && chars[start - 1].is_whitespace() {
            start -= 1;
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        if start > 0 {
            let kind = word(chars[start - 1]);
            while start > 0 && !chars[start - 1].is_whitespace() && word(chars[start - 1]) == kind {
                start -= 1;
            }
        }
        self.buffer.delete(Pos::new(row, start), self.cursor);
        self.cursor = Pos::new(row, start);
    }

    fn delete_line_before(&mut self) {
        let Pos { row, col } = self.cursor;
        let indent = self.buffer.first_non_blank(row);
        let start = if col > indent { indent } else { 0 };
        self.buffer.delete(Pos::new(row, start), self.cursor);
        self.cursor = Pos::new(row, start);
    }
}
