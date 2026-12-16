use ratatui::text::Span;

use super::text::{ceil_boundary, is_number_byte, is_word_byte, span_while, string_end};
use crate::tui::theme::{fg, BLUE, GREEN, MAGENTA, MUTED, ORANGE, SUBTLE, TEXT};

const KEYWORDS: &[&str] = &[
    "let", "const", "if", "else", "fn", "return", "for", "in", "while", "loop", "break",
    "continue", "throw", "try", "catch", "switch", "true", "false",
];

const BUILTINS: &[&str] = &[
    "get",
    "set",
    "unset",
    "has",
    "env",
    "test",
    "assert",
    "assert_eq",
    "log",
    "print",
    "debug",
    "json",
    "to_json",
    "uuid",
    "now",
    "now_iso",
    "rand_int",
    "base64",
    "unbase64",
    "url_encode",
    "request",
    "response",
];

pub fn line(text: &str) -> Vec<Span<'static>> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let (end, color) = if text[index..].starts_with("//") {
            (bytes.len(), MUTED)
        } else if byte == b'"' || byte == b'\'' || byte == b'`' {
            (ceil_boundary(text, string_end(bytes, index, byte)), GREEN)
        } else if byte.is_ascii_digit() {
            (span_while(bytes, index + 1, is_number_byte), ORANGE)
        } else if byte.is_ascii_alphabetic() || byte == b'_' {
            let end = span_while(bytes, index, is_word_byte);
            let word = &text[index..end];
            let color = if KEYWORDS.contains(&word) {
                MAGENTA
            } else if BUILTINS.contains(&word) {
                BLUE
            } else {
                TEXT
            };
            (end, color)
        } else {
            let end = span_while(bytes, index + 1, |b| {
                !matches!(b, b'"' | b'\'' | b'`' | b'/' | b'_') && !b.is_ascii_alphanumeric()
            });
            (ceil_boundary(text, end), SUBTLE)
        };
        spans.push(Span::styled(text[index..end].to_string(), fg(color)));
        index = end;
    }
    spans
}
