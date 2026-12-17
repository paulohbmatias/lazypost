mod palettes;

use std::sync::atomic::{AtomicUsize, Ordering};

use ratatui::style::{Color, Modifier, Style};

pub use palettes::PALETTES;

pub const DEFAULT_THEME: &str = "tokyo-night";

#[derive(Debug)]
pub struct Palette {
    pub name: &'static str,
    pub light: bool,
    pub base: Color,
    pub mantle: Color,
    pub surface: Color,
    pub border: Color,
    pub text: Color,
    pub subtle: Color,
    pub muted: Color,
    pub accent: Color,
    pub cyan: Color,
    pub magenta: Color,
    pub green: Color,
    pub yellow: Color,
    pub orange: Color,
    pub red: Color,
    pub visual: Color,
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn palette() -> &'static Palette {
    &PALETTES[CURRENT.load(Ordering::Relaxed).min(PALETTES.len() - 1)]
}

pub fn set_theme(name: &str) -> bool {
    let wanted = name.trim().to_ascii_lowercase().replace([' ', '_'], "-");
    match PALETTES.iter().position(|p| p.name == wanted) {
        Some(index) => {
            CURRENT.store(index, Ordering::Relaxed);
            true
        }
        None => false,
    }
}

pub fn theme_names() -> impl Iterator<Item = &'static str> {
    PALETTES.iter().map(|p| p.name)
}

pub fn fg(color: Color) -> Style {
    Style::new().fg(color)
}

pub fn bold(color: Color) -> Style {
    fg(color).add_modifier(Modifier::BOLD)
}

pub fn badge(background: Color) -> Style {
    Style::new()
        .fg(palette().base)
        .bg(background)
        .add_modifier(Modifier::BOLD)
}

pub fn border(focused: bool) -> Style {
    fg(if focused {
        palette().accent
    } else {
        palette().border
    })
}

pub fn selection(focused: bool) -> Style {
    let style = Style::new().bg(palette().surface);
    if focused {
        style.add_modifier(Modifier::BOLD)
    } else {
        style
    }
}

pub fn search_match() -> Style {
    Style::new().fg(palette().base).bg(palette().yellow)
}

pub fn method(method: &str) -> Color {
    match method.to_ascii_uppercase().as_str() {
        "GET" => palette().green,
        "POST" => palette().yellow,
        "PUT" => palette().accent,
        "PATCH" => palette().magenta,
        "DELETE" => palette().red,
        _ => palette().cyan,
    }
}

pub fn method_label(method: &str) -> String {
    let upper = method.to_ascii_uppercase();
    let short = match upper.as_str() {
        "DELETE" => "DEL",
        "OPTIONS" => "OPT",
        "PATCH" => "PTCH",
        other => other,
    };
    format!("{short:<4}")
}

pub fn status(code: u16) -> Color {
    match code {
        200..=299 => palette().green,
        300..=399 => palette().cyan,
        400..=499 => palette().yellow,
        _ => palette().red,
    }
}
