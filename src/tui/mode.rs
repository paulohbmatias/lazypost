use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::menu::Menu;
use super::picker::Picker;

const NOTICE_TTL: Duration = Duration::from_secs(6);
const MAX_COUNT: usize = 9999;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Command,
    Search,
    Prompt(Prompt),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    NewRequest,
    NewFolder,
    Rename(PathBuf),
    Move(PathBuf),
    SaveResponse,
    Message(PathBuf),
    ConfirmDelete(PathBuf),
}

#[derive(Debug)]
pub enum Overlay {
    Help { scroll: usize },
    Variables { cursor: usize },
    Picker(Picker),
    Runner,
    Menu(Menu),
    Value(Box<crate::tui::reader::ValueView>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Error,
}

#[derive(Debug, Clone)]
pub struct Notice {
    pub text: String,
    pub level: NoticeLevel,
    at: Instant,
}

impl Notice {
    pub fn new(text: String, level: NoticeLevel) -> Notice {
        Notice {
            text,
            level,
            at: Instant::now(),
        }
    }

    pub fn is_expired(&self) -> bool {
        self.level == NoticeLevel::Info && self.at.elapsed() > NOTICE_TTL
    }
}

#[derive(Debug, Default)]
pub struct KeyState {
    pub pending: Option<char>,
    count: Option<usize>,
}

impl KeyState {
    pub fn accepts_digit(&self, digit: usize) -> bool {
        digit != 0 || self.count.is_some()
    }

    pub fn push_digit(&mut self, digit: usize) {
        let count = self
            .count
            .unwrap_or(0)
            .saturating_mul(10)
            .saturating_add(digit);
        self.count = Some(count.min(MAX_COUNT));
    }

    pub fn take_count(&mut self) -> usize {
        self.count.take().unwrap_or(1).max(1)
    }

    pub fn restore_count(&mut self, count: usize) {
        self.count = (count > 1).then_some(count);
    }

    pub fn display(&self) -> String {
        let count = self.count.map(|c| c.to_string()).unwrap_or_default();
        let pending = match self.pending {
            Some(' ') => "␣".to_string(),
            Some(c) => c.to_string(),
            None => String::new(),
        };
        format!("{count}{pending}")
    }
}

#[derive(Debug, Default)]
pub struct SearchState {
    pub query: String,
    pub backup: String,
    pub editor_forward: Option<bool>,
}
