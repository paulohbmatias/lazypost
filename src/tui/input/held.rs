use std::ops::Range;

use super::paste::could_be_a_paste;

const MOST_KEYS_BEFORE: usize = 8;

pub struct Held {
    text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    pub keys: Range<usize>,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Unrelated,
    Unfinished,
    MissingEnd,
    Finished,
}

fn may_be_lost(c: char) -> bool {
    match c {
        '\n' | '\t' | ' '..='~' => false,
        '\u{10000}'..=char::MAX => true,
        _ => !c.is_alphabetic(),
    }
}

fn is_optional(rest: &str) -> bool {
    rest.chars().all(|c| c.is_whitespace() || may_be_lost(c))
}

impl Held {
    pub fn new(text: &str) -> Held {
        Held {
            text: text.replace("\r\n", "\n").replace('\r', "\n"),
        }
    }

    fn follow(&self, typed: &[char]) -> Option<(usize, &str)> {
        let mut held = self.text.chars();
        let mut used = 0;
        while used < typed.len() {
            let Some(c) = held.next() else { break };
            if c == typed[used] {
                used += 1;
            } else if !may_be_lost(c) {
                return None;
            }
        }
        Some((used, held.as_str()))
    }

    pub fn progress(&self, typed: &[char]) -> Progress {
        match self.follow(typed) {
            Some((used, "")) if used == typed.len() => Progress::Finished,
            Some((used, rest)) if used == typed.len() && is_optional(rest) => Progress::MissingEnd,
            Some((used, _)) if used == typed.len() => Progress::Unfinished,
            _ => Progress::Unrelated,
        }
    }

    pub fn find_in(&self, typed: &[char]) -> Option<Found> {
        (0..typed.len().min(MOST_KEYS_BEFORE + 1)).find_map(|start| {
            let (used, rest) = self.follow(&typed[start..])?;
            let keys = start..start + used;
            let is_whole = is_optional(rest) && could_be_a_paste(&typed[keys.clone()]);
            is_whole.then(|| {
                let untyped_end = rest.len() - rest.trim_end().len();
                Found {
                    keys,
                    text: self.text[..self.text.len() - untyped_end].to_string(),
                }
            })
        })
    }

    pub fn has_piece(&self, typed: &str) -> bool {
        self.text.contains(typed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    fn found(held: &str, keys: &str) -> Option<(Range<usize>, String)> {
        let found = Held::new(held).find_in(&typed(keys))?;
        Some((found.keys, found.text))
    }

    #[test]
    fn the_whole_clipboard_is_found_among_the_keys() {
        let held = "vars:\r\n  a: 1\r\n";
        let text = "vars:\n  a: 1\n";
        assert_eq!(found(held, text), Some((0..13, text.into())));
        let surrounded = format!("i{text}:w\n");
        assert_eq!(found(held, &surrounded), Some((1..14, text.into())));
        assert_eq!(found(held, "vars:\n  b: 1\n"), None);
        assert_eq!(found(held, "vars:\n"), None);
    }

    #[test]
    fn an_end_trimmed_by_the_terminal_is_not_missed() {
        assert_eq!(
            found("curl a.test \n", "curl a.test"),
            Some((0..11, "curl a.test".into()))
        );
    }

    #[test]
    fn characters_the_console_loses_come_back() {
        assert_eq!(
            found("ok 😀 → açaí 日本 🎉", "ok   açaí 日本 "),
            Some((0..13, "ok 😀 → açaí 日本 🎉".into()))
        );
        assert_eq!(found("ok → no", "ok → no"), Some((0..7, "ok → no".into())));
        assert_eq!(found("a: {b}", "a: b"), None);
    }

    #[test]
    fn short_or_repeated_keys_are_not_a_paste() {
        assert_eq!(found("dy", "dy"), None);
        assert_eq!(found("jjjj", "jjjj"), None);
        assert_eq!(found("", "abc"), None);
    }

    #[test]
    fn progress_tells_how_much_is_still_to_come() {
        let held = Held::new("curl a.test 😀\n");
        let progress = |text: &str| held.progress(&typed(text));
        assert_eq!(progress("curl a"), Progress::Unfinished);
        assert_eq!(progress("curl a.test "), Progress::MissingEnd);
        assert_eq!(progress("curl a.test \n"), Progress::Finished);
        assert_eq!(progress("curl b"), Progress::Unrelated);
        assert_eq!(progress("curl a.test \nj"), Progress::Unrelated);
    }
}
