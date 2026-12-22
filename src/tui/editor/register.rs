use std::collections::BTreeMap;

use ratatui::crossterm::event::KeyEvent;

use super::command::{plain_char, Parsed};
use super::Editor;

pub const LAST_YANK: char = '0';
const DISCARD: char = '_';

pub trait Host {
    fn read_clipboard(&mut self) -> Option<String>;
    fn write_clipboard(&mut self, text: &str);
    fn registers(&mut self) -> &mut Registers;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Register {
    pub text: String,
    pub linewise: bool,
}

impl Register {
    pub fn new(text: String, linewise: bool) -> Register {
        Register { text, linewise }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Key(KeyEvent),
    Search { query: String, forward: bool },
    Substitute(String),
}

#[derive(Debug, Default)]
pub struct Registers {
    texts: BTreeMap<char, Register>,
    macros: BTreeMap<char, Vec<Step>>,
    last_macro: Option<char>,
}

impl Registers {
    pub fn text(&self, name: char) -> Option<&Register> {
        self.texts.get(&name.to_ascii_lowercase())
    }

    pub fn set_text(&mut self, name: char, register: Register) {
        if !name.is_ascii_uppercase() {
            self.texts.insert(name, register);
            return;
        }
        let current = self.texts.entry(name.to_ascii_lowercase()).or_default();
        if register.linewise && !current.linewise && !current.text.is_empty() {
            current.text.push('\n');
        }
        current.linewise |= register.linewise;
        current.text.push_str(&register.text);
        if current.linewise && !current.text.ends_with('\n') {
            current.text.push('\n');
        }
    }

    pub fn set_macro(&mut self, name: char, steps: Vec<Step>) {
        let slot = self.macros.entry(name.to_ascii_lowercase()).or_default();
        if !name.is_ascii_uppercase() {
            slot.clear();
        }
        slot.extend(steps);
    }

    pub fn start_macro(&mut self, name: char) -> Option<Vec<Step>> {
        let name = match name {
            '@' => self.last_macro?,
            name => name.to_ascii_lowercase(),
        };
        let steps = self.macros.get(&name)?.clone();
        self.last_macro = Some(name);
        Some(steps)
    }

    pub fn describe(&self) -> Vec<String> {
        let texts = self
            .texts
            .iter()
            .map(|(name, register)| format!("\"{name}  {}", register.text.trim_end()));
        let macros = self
            .macros
            .iter()
            .map(|(name, steps)| format!("@{name}  {}", notation(steps)));
        texts.chain(macros).collect()
    }
}

fn notation(steps: &[Step]) -> String {
    steps
        .iter()
        .map(|step| match step {
            Step::Key(key) => super::macros::key_name(key),
            Step::Search { query, forward } => {
                format!("{}{query}<CR>", if *forward { '/' } else { '?' })
            }
            Step::Substitute(command) => format!(":{command}<CR>"),
        })
        .collect()
}

pub fn split_register(keys: &[KeyEvent]) -> Parsed<(Option<char>, Vec<KeyEvent>)> {
    let is_digit = |key: &KeyEvent| plain_char(key).is_some_and(|c| c.is_ascii_digit());
    let start = keys.iter().take_while(|key| is_digit(key)).count();
    if keys.get(start).and_then(plain_char) != Some('"') {
        return Parsed::Done((None, keys.to_vec()));
    }
    let Some(name) = keys.get(start + 1) else {
        return Parsed::Pending;
    };
    let Some(name) = plain_char(name).filter(|c| c.is_ascii_alphabetic() || "0\"+*_".contains(*c))
    else {
        return Parsed::Invalid;
    };
    let rest = &keys[start + 2..];
    let counted_again = rest
        .first()
        .and_then(plain_char)
        .is_some_and(|c| c.is_ascii_digit() && c != '0');
    let count = if counted_again { &[] } else { &keys[..start] };
    Parsed::Done((Some(name), [count, rest].concat()))
}

impl Editor {
    pub(super) fn store(&mut self, text: String, linewise: bool, yank: bool, host: &mut dyn Host) {
        let register = Register::new(text, linewise);
        match self.chosen_register {
            Some(DISCARD) => {}
            Some(name) if name.is_ascii_alphabetic() => {
                self.notice = Some(format!(
                    "{} chars in register {}",
                    register.text.trim_end().chars().count(),
                    name.to_ascii_lowercase()
                ));
                host.registers().set_text(name, register);
            }
            _ => {
                if yank {
                    host.registers().set_text(LAST_YANK, register.clone());
                }
                host.write_clipboard(&register.text);
                self.register = register;
            }
        }
    }

    pub(super) fn fetch(&mut self, host: &mut dyn Host) -> Register {
        match self.chosen_register {
            Some(DISCARD) => return Register::default(),
            Some(name) if name.is_ascii_alphabetic() || name == LAST_YANK => {
                let found = host.registers().text(name).cloned();
                if found.is_none() {
                    self.notice = Some(format!("register {name} is empty"));
                }
                return found.unwrap_or_default();
            }
            _ => {}
        }
        match host.read_clipboard() {
            Some(text) if !text.is_empty() && text != self.register.text => {
                let text = text.replace("\r\n", "\n");
                let linewise = text.ends_with('\n');
                Register { text, linewise }
            }
            _ => self.register.clone(),
        }
    }
}
