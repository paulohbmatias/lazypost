use std::fmt::Write;

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use unicode_width::UnicodeWidthStr;

const DEFAULT_FG: &str = "#cccccc";
const DEFAULT_BG: &str = "#0c0c0c";

pub fn to_html(buffer: &Buffer, title: &str) -> String {
    let mut body = String::new();
    for y in 0..buffer.area.height {
        let mut x = 0;
        while x < buffer.area.width {
            let cell = &buffer[(x, y)];
            let mut fg = css(cell.fg, DEFAULT_FG);
            let mut bg = css(cell.bg, DEFAULT_BG);
            if cell.modifier.contains(Modifier::REVERSED) {
                std::mem::swap(&mut fg, &mut bg);
            }
            let width = cell.symbol().width().max(1);
            let mut style = format!("color:{fg};background:{bg};width:{width}ch");
            if cell.modifier.contains(Modifier::BOLD) {
                style.push_str(";font-weight:bold");
            }
            if cell.modifier.contains(Modifier::ITALIC) {
                style.push_str(";font-style:italic");
            }
            if cell.modifier.contains(Modifier::UNDERLINED) {
                style.push_str(";text-decoration:underline");
            }
            if cell.modifier.contains(Modifier::DIM) {
                style.push_str(";opacity:.6");
            }
            let symbol = match cell.symbol() {
                "<" => "&lt;",
                ">" => "&gt;",
                "&" => "&amp;",
                other => other,
            };
            let _ = write!(body, "<span style=\"{style}\">{symbol}</span>");
            x += width as u16;
        }
        body.push('\n');
    }
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>body{{margin:0;background:{DEFAULT_BG}}}pre{{margin:0;padding:4px;font:14px/18px 'Cascadia Mono','Cascadia Code',Consolas,monospace;background:{DEFAULT_BG}}}span{{display:inline-block;height:18px;vertical-align:top;overflow:hidden;white-space:pre}}</style></head><body><pre>{body}</pre><script>const p=document.querySelector('pre');p.style.zoom=Math.min(1,innerWidth/p.scrollWidth)</script></body></html>"
    )
}

fn css(color: Color, default: &str) -> String {
    match color {
        Color::Reset => default.to_string(),
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        Color::Black => "#0c0c0c".into(),
        Color::Red => "#c50f1f".into(),
        Color::Green => "#13a10e".into(),
        Color::Yellow => "#c19c00".into(),
        Color::Blue => "#0037da".into(),
        Color::Magenta => "#881798".into(),
        Color::Cyan => "#3a96dd".into(),
        Color::Gray => "#cccccc".into(),
        Color::DarkGray => "#767676".into(),
        Color::LightRed => "#e74856".into(),
        Color::LightGreen => "#16c60c".into(),
        Color::LightYellow => "#f9f1a5".into(),
        Color::LightBlue => "#3b78ff".into(),
        Color::LightMagenta => "#b4009e".into(),
        Color::LightCyan => "#61d6d6".into(),
        Color::White => "#f2f2f2".into(),
        Color::Indexed(_) => default.to_string(),
    }
}
