use ratatui::text::Span;

use super::text::{ceil_boundary, is_number_byte, is_word_byte, span_while, string_end};
use crate::tui::theme::{fg, BLUE, GREEN, MAGENTA, ORANGE, SUBTLE, TEXT};

pub fn line(text: &str) -> Vec<Span<'static>> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let (end, color) = if byte == b'"' {
            let end = ceil_boundary(text, string_end(bytes, index, b'"'));
            let next = span_while(bytes, end, |b| b == b' ');
            let is_key = bytes.get(next) == Some(&b':');
            (end, if is_key { BLUE } else { GREEN })
        } else if byte == b'-' || byte.is_ascii_digit() {
            (span_while(bytes, index + 1, is_number_byte), ORANGE)
        } else if byte.is_ascii_alphabetic() {
            let end = span_while(bytes, index, is_word_byte);
            let color = match &text[index..end] {
                "true" | "false" => ORANGE,
                "null" => MAGENTA,
                _ => TEXT,
            };
            (end, color)
        } else {
            let end = span_while(bytes, index + 1, |b| {
                b != b'"' && b != b'-' && !b.is_ascii_alphanumeric()
            });
            (ceil_boundary(text, end), SUBTLE)
        };
        spans.push(Span::styled(text[index..end].to_string(), fg(color)));
        index = end;
    }
    spans
}
