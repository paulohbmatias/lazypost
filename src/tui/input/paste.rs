use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind};

use super::ALT_GR;

const FEWEST_KEYS: usize = 3;
const FASTEST_TYPING: Duration = Duration::from_millis(25);

#[derive(Debug, Default)]
pub struct Flood {
    keys: usize,
    last: Option<KeyCode>,
    is_varied: bool,
}

impl Flood {
    pub fn of(keys: &[KeyEvent]) -> Flood {
        let mut flood = Flood::default();
        for key in keys {
            flood.add(key);
        }
        flood
    }

    pub fn add(&mut self, key: &KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        self.keys += 1;
        let previous = self.last.replace(key.code);
        self.is_varied |= previous.is_some_and(|code| code != key.code);
    }

    pub fn could_be_a_paste(&self) -> bool {
        self.is_varied && self.keys >= FEWEST_KEYS
    }

    pub fn is_faster_than_typing(&self, span: Duration) -> bool {
        let typing = FASTEST_TYPING * u32::try_from(self.keys).unwrap_or(u32::MAX);
        self.could_be_a_paste() && span < typing
    }
}

pub fn text_of(keys: &[KeyEvent]) -> Option<String> {
    keys.iter()
        .map(|key| match key.code {
            KeyCode::Char(c) if !key.modifiers.intersects(ALT_GR) => Some(c),
            KeyCode::Enter => Some('\n'),
            KeyCode::Tab => Some('\t'),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::KeyModifiers;

    use super::*;

    fn keys(text: &str) -> Vec<KeyEvent> {
        text.chars()
            .map(|c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE))
            .collect()
    }

    #[test]
    fn only_varied_keys_that_arrive_together_are_a_flood() {
        let flood = Flood::of(&keys("curl a.io"));
        assert!(flood.is_faster_than_typing(Duration::from_millis(200)));
        assert!(!flood.is_faster_than_typing(Duration::from_millis(300)));
        let held = Flood::of(&keys("jjjjjjjjj"));
        assert!(!held.is_faster_than_typing(Duration::from_millis(5)));
        let pair = Flood::of(&keys("gg"));
        assert!(!pair.is_faster_than_typing(Duration::ZERO));
    }

    #[test]
    fn releases_do_not_make_typing_look_faster() {
        let mut flood = Flood::default();
        for key in keys("ab") {
            flood.add(&key);
            flood.add(&KeyEvent::new_with_kind(
                key.code,
                key.modifiers,
                KeyEventKind::Release,
            ));
        }
        assert!(!flood.is_faster_than_typing(Duration::from_millis(60)));
    }

    #[test]
    fn shortcuts_are_not_text() {
        let mut typed = keys("abc");
        assert_eq!(text_of(&typed).as_deref(), Some("abc"));
        typed.push(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL));
        assert_eq!(text_of(&typed), None);
    }
}
