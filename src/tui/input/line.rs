use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineEvent {
    Submit(String),
    Cancel,
    Changed,
    Ignored,
}

#[derive(Debug, Default, Clone)]
pub struct LineInput {
    text: String,
    cursor: usize,
}

impl LineInput {
    pub fn with_text(text: &str) -> LineInput {
        LineInput {
            text: text.to_string(),
            cursor: text.len(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn insert_str(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        self.text.insert_str(self.cursor, &text);
        self.cursor += text.len();
    }

    pub fn before_cursor(&self) -> &str {
        &self.text[..self.cursor]
    }

    pub fn after_cursor(&self) -> &str {
        &self.text[self.cursor..]
    }

    pub fn replace(&mut self, start: usize, end: usize, text: &str) {
        let byte = |column: usize| {
            self.text
                .char_indices()
                .nth(column)
                .map_or(self.text.len(), |(index, _)| index)
        };
        let (from, to) = (byte(start), byte(end));
        self.text.replace_range(from..to, text);
        self.cursor = from + text.len();
    }

    pub fn cursor_column(&self) -> u16 {
        self.text[..self.cursor].width() as u16
    }

    pub fn handle(&mut self, key: &KeyEvent) -> LineEvent {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Enter => LineEvent::Submit(self.text.clone()),
            KeyCode::Esc => LineEvent::Cancel,
            KeyCode::Backspace if self.text.is_empty() => LineEvent::Cancel,
            KeyCode::Backspace => self.edit(|line| line.delete_before(1)),
            KeyCode::Delete => self.edit(|line| line.delete_after()),
            KeyCode::Left => self.navigate(|line| line.cursor = line.previous_boundary()),
            KeyCode::Right => self.navigate(|line| line.cursor = line.next_boundary()),
            KeyCode::Home => self.navigate(|line| line.cursor = 0),
            KeyCode::End => self.navigate(|line| line.cursor = line.text.len()),
            KeyCode::Char('a') if ctrl => self.navigate(|line| line.cursor = 0),
            KeyCode::Char('e') if ctrl => self.navigate(|line| line.cursor = line.text.len()),
            KeyCode::Char('u') if ctrl => self.edit(|line| {
                line.text.drain(..line.cursor);
                line.cursor = 0;
            }),
            KeyCode::Char('w') if ctrl => self.edit(LineInput::delete_word),
            KeyCode::Char(c) if !ctrl => self.edit(|line| {
                line.text.insert(line.cursor, c);
                line.cursor += c.len_utf8();
            }),
            _ => LineEvent::Ignored,
        }
    }

    fn edit(&mut self, change: impl FnOnce(&mut LineInput)) -> LineEvent {
        change(self);
        LineEvent::Changed
    }

    fn navigate(&mut self, change: impl FnOnce(&mut LineInput)) -> LineEvent {
        change(self);
        LineEvent::Ignored
    }

    fn previous_boundary(&self) -> usize {
        self.text[..self.cursor]
            .char_indices()
            .last()
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    fn next_boundary(&self) -> usize {
        self.text[self.cursor..]
            .chars()
            .next()
            .map(|c| self.cursor + c.len_utf8())
            .unwrap_or(self.cursor)
    }

    fn delete_before(&mut self, count: usize) {
        for _ in 0..count {
            let start = self.previous_boundary();
            self.text.drain(start..self.cursor);
            self.cursor = start;
        }
    }

    fn delete_after(&mut self) {
        let end = self.next_boundary();
        self.text.drain(self.cursor..end);
    }

    fn delete_word(&mut self) {
        let before = &self.text[..self.cursor];
        let trimmed = before.trim_end();
        let start = trimmed
            .rfind(|c: char| c.is_whitespace() || c == '/')
            .map(|i| i + 1)
            .unwrap_or(0);
        self.text.drain(start..self.cursor);
        self.cursor = start;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(line: &mut LineInput, code: KeyCode, modifiers: KeyModifiers) -> LineEvent {
        line.handle(&KeyEvent::new(code, modifiers))
    }

    #[test]
    fn edits_at_cursor() {
        let mut line = LineInput::with_text("users/lst");
        press(&mut line, KeyCode::Left, KeyModifiers::NONE);
        press(&mut line, KeyCode::Left, KeyModifiers::NONE);
        press(&mut line, KeyCode::Char('i'), KeyModifiers::NONE);
        assert_eq!(line.text(), "users/list");
        press(&mut line, KeyCode::End, KeyModifiers::NONE);
        press(&mut line, KeyCode::Char('w'), KeyModifiers::CONTROL);
        assert_eq!(line.text(), "users/");
        assert_eq!(
            press(&mut line, KeyCode::Enter, KeyModifiers::NONE),
            LineEvent::Submit("users/".into())
        );
    }
}
