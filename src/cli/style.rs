use std::io::IsTerminal;
use std::sync::OnceLock;

pub enum Tone {
    Green,
    Red,
    Yellow,
    Cyan,
    Dim,
    Bold,
}

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED
        .get_or_init(|| std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none())
}

pub fn paint(text: impl AsRef<str>, tone: Tone) -> String {
    let text = text.as_ref();
    if !enabled() {
        return text.to_string();
    }
    let code = match tone {
        Tone::Green => "32",
        Tone::Red => "31",
        Tone::Yellow => "33",
        Tone::Cyan => "36",
        Tone::Dim => "2",
        Tone::Bold => "1",
    };
    format!("\x1b[{code}m{text}\x1b[0m")
}

pub fn status(code: u16) -> Tone {
    match code {
        100..=299 => Tone::Green,
        300..=399 => Tone::Cyan,
        400..=499 => Tone::Yellow,
        _ => Tone::Red,
    }
}
