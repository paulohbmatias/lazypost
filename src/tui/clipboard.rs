use std::io::Write;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use super::editor::{Host, Registers};

pub const CLIPBOARD_VARIABLE: &str = "LAZYPOST_CLIPBOARD";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    System,
    Terminal,
    Internal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    System,
    Terminal,
    Internal,
}

pub struct Clipboard {
    backend: Backend,
    system: Option<arboard::Clipboard>,
    last: Option<String>,
    tmux: bool,
    copies: usize,
    via: Option<Copied>,
    registers: Registers,
}

impl Default for Clipboard {
    fn default() -> Clipboard {
        let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        Clipboard {
            backend: choose_backend(&env),
            system: None,
            last: None,
            tmux: env("TMUX").is_some(),
            copies: 0,
            via: None,
            registers: Registers::default(),
        }
    }
}

const EXCERPT_LENGTH: usize = 50;

fn excerpt(text: &str) -> String {
    if text.chars().count() <= EXCERPT_LENGTH {
        return text.to_string();
    }
    let start: String = text.chars().take(EXCERPT_LENGTH).collect();
    format!("{start}…")
}

impl Clipboard {
    pub fn copies(&self) -> usize {
        self.copies
    }

    pub fn describe_last(&self) -> String {
        let text = self.last.as_deref().unwrap_or_default();
        let lines = text.lines().count();
        let amount = if lines > 1 {
            format!("{lines} lines")
        } else {
            format!("{} chars", text.chars().count())
        };
        let excerpt = match lines {
            1 => format!(": {}", excerpt(text.trim())),
            _ => String::new(),
        };
        match self.via {
            Some(Copied::Terminal) => format!("copied {amount} through the terminal{excerpt}"),
            Some(Copied::Internal) => format!("copied {amount} inside lazypost{excerpt}"),
            _ => format!("copied {amount}{excerpt}"),
        }
    }

    pub fn copy(&mut self, text: String) -> Result<Copied, String> {
        let copied = self.copy_text(text);
        self.copies += 1;
        self.via = copied.as_ref().ok().copied();
        copied
    }

    #[cfg(test)]
    pub fn internal() -> Clipboard {
        Clipboard {
            backend: Backend::Internal,
            ..Clipboard::default()
        }
    }

    #[cfg(test)]
    pub fn last_copied(&self) -> Option<&str> {
        self.last.as_deref()
    }

    fn copy_text(&mut self, text: String) -> Result<Copied, String> {
        self.last = Some(text.clone());
        if self.backend == Backend::Internal {
            return Ok(Copied::Internal);
        }
        if self.backend == Backend::System {
            if let Ok(()) = self
                .system()
                .and_then(|clipboard| clipboard.set_text(text.clone()).map_err(|e| e.to_string()))
            {
                return Ok(Copied::System);
            }
        }
        let mut out = std::io::stdout();
        out.write_all(osc52(&text, self.tmux).as_bytes())
            .and_then(|()| out.flush())
            .map_err(|error| format!("could not copy through the terminal: {error}"))?;
        Ok(Copied::Terminal)
    }

    pub fn paste(&mut self) -> Result<String, String> {
        if self.backend == Backend::System {
            if let Ok(text) = self
                .system()
                .and_then(|clipboard| clipboard.get_text().map_err(|e| e.to_string()))
            {
                return Ok(text);
            }
        }
        self.last.clone().ok_or_else(|| {
            "the system clipboard cannot be read here: paste into lazypost with your terminal instead"
                .to_string()
        })
    }

    pub fn holds(&mut self, text: &str) -> bool {
        self.paste()
            .is_ok_and(|held| held.replace("\r\n", "\n").contains(text))
    }

    fn system(&mut self) -> Result<&mut arboard::Clipboard, String> {
        if self.system.is_none() {
            self.system = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        self.system
            .as_mut()
            .ok_or_else(|| "clipboard unavailable".to_string())
    }
}

impl Host for Clipboard {
    fn read_clipboard(&mut self) -> Option<String> {
        self.paste().ok()
    }

    fn write_clipboard(&mut self, text: &str) {
        let _ = self.copy(text.to_string());
    }

    fn registers(&mut self) -> &mut Registers {
        &mut self.registers
    }
}

pub fn choose_backend(env: &dyn Fn(&str) -> Option<String>) -> Backend {
    match env(CLIPBOARD_VARIABLE).as_deref() {
        Some("osc52" | "terminal") => return Backend::Terminal,
        Some("system") => return Backend::System,
        Some("off" | "internal") => return Backend::Internal,
        _ => {}
    }
    if env("SSH_CONNECTION").is_some() || env("SSH_TTY").is_some() {
        return Backend::Terminal;
    }
    if cfg!(any(windows, target_os = "macos")) {
        return Backend::System;
    }
    if env("DISPLAY").is_some() || env("WAYLAND_DISPLAY").is_some() {
        Backend::System
    } else {
        Backend::Terminal
    }
}

pub fn osc52(text: &str, tmux: bool) -> String {
    let sequence = format!("\x1b]52;c;{}\x07", STANDARD.encode(text));
    if tmux {
        format!("\x1bPtmux;{}\x1b\\", sequence.replace('\x1b', "\x1b\x1b"))
    } else {
        sequence
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn ssh_and_headless_sessions_copy_through_the_terminal() {
        assert_eq!(
            choose_backend(&env(&[("SSH_TTY", "/dev/pts/1"), ("DISPLAY", ":0")])),
            Backend::Terminal
        );
        assert_eq!(
            choose_backend(&env(&[("LAZYPOST_CLIPBOARD", "system"), ("SSH_TTY", "x")])),
            Backend::System
        );
        assert_eq!(
            choose_backend(&env(&[("LAZYPOST_CLIPBOARD", "osc52")])),
            Backend::Terminal
        );
        if cfg!(all(unix, not(target_os = "macos"))) {
            assert_eq!(choose_backend(&env(&[])), Backend::Terminal);
            assert_eq!(
                choose_backend(&env(&[("WAYLAND_DISPLAY", "wayland-0")])),
                Backend::System
            );
        } else {
            assert_eq!(choose_backend(&env(&[])), Backend::System);
        }
    }

    #[test]
    fn osc52_encodes_the_text_and_wraps_it_for_tmux() {
        assert_eq!(osc52("hi", false), "\x1b]52;c;aGk=\x07");
        assert_eq!(osc52("hi", true), "\x1bPtmux;\x1b\x1b]52;c;aGk=\x07\x1b\\");
    }

    #[test]
    fn paste_falls_back_to_the_last_copied_text() {
        let mut clipboard = Clipboard {
            backend: Backend::Terminal,
            system: None,
            last: None,
            tmux: false,
            copies: 0,
            via: None,
            registers: Registers::default(),
        };
        assert!(clipboard.paste().is_err());
        clipboard.last = Some("token".into());
        assert_eq!(clipboard.paste().unwrap(), "token");
    }
}
