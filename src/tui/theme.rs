use ratatui::style::{Color, Modifier, Style};

pub const SURFACE: Color = Color::Rgb(0x29, 0x2e, 0x42);
pub const BASE: Color = Color::Rgb(0x16, 0x16, 0x1e);
pub const TEXT: Color = Color::Rgb(0xc0, 0xca, 0xf5);
pub const SUBTLE: Color = Color::Rgb(0xa9, 0xb1, 0xd6);
pub const MUTED: Color = Color::Rgb(0x56, 0x5f, 0x89);
pub const BORDER: Color = Color::Rgb(0x3b, 0x42, 0x61);
pub const BLUE: Color = Color::Rgb(0x7a, 0xa2, 0xf7);
pub const CYAN: Color = Color::Rgb(0x7d, 0xcf, 0xff);
pub const MAGENTA: Color = Color::Rgb(0xbb, 0x9a, 0xf7);
pub const GREEN: Color = Color::Rgb(0x9e, 0xce, 0x6a);
pub const YELLOW: Color = Color::Rgb(0xe0, 0xaf, 0x68);
pub const ORANGE: Color = Color::Rgb(0xff, 0x9e, 0x64);
pub const RED: Color = Color::Rgb(0xf7, 0x76, 0x8e);
pub const VISUAL: Color = Color::Rgb(0x2d, 0x3f, 0x76);

pub fn fg(color: Color) -> Style {
    Style::new().fg(color)
}

pub fn bold(color: Color) -> Style {
    fg(color).add_modifier(Modifier::BOLD)
}

pub fn badge(background: Color) -> Style {
    Style::new()
        .fg(BASE)
        .bg(background)
        .add_modifier(Modifier::BOLD)
}

pub fn border(focused: bool) -> Style {
    fg(if focused { BLUE } else { BORDER })
}

pub fn selection(focused: bool) -> Style {
    let style = Style::new().bg(SURFACE);
    if focused {
        style.add_modifier(Modifier::BOLD)
    } else {
        style
    }
}

pub fn search_match() -> Style {
    Style::new().fg(BASE).bg(YELLOW)
}

pub fn method(method: &str) -> Color {
    match method.to_ascii_uppercase().as_str() {
        "GET" => GREEN,
        "POST" => YELLOW,
        "PUT" => BLUE,
        "PATCH" => MAGENTA,
        "DELETE" => RED,
        _ => CYAN,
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
        200..=299 => GREEN,
        300..=399 => CYAN,
        400..=499 => YELLOW,
        _ => RED,
    }
}
