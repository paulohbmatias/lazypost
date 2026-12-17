use ratatui::text::Span;

use super::text::{ceil_boundary, is_number_byte, is_word_byte, span_while, string_end};
use crate::tui::theme::{fg, palette};

const KEYWORDS: &[&str] = &[
    "const",
    "let",
    "var",
    "function",
    "return",
    "if",
    "else",
    "for",
    "of",
    "in",
    "while",
    "do",
    "break",
    "continue",
    "switch",
    "case",
    "default",
    "throw",
    "try",
    "catch",
    "finally",
    "new",
    "class",
    "extends",
    "async",
    "await",
    "typeof",
    "instanceof",
    "delete",
    "void",
    "this",
    "true",
    "false",
    "null",
    "undefined",
];

const BUILTINS: &[&str] = &[
    "pm",
    "console",
    "require",
    "expect",
    "assert",
    "postman",
    "tests",
    "CryptoJS",
    "_",
    "JSON",
    "Math",
    "Date",
    "Promise",
    "Object",
    "Array",
    "String",
    "Number",
    "setTimeout",
    "btoa",
    "atob",
    "tv4",
    "responseBody",
    "responseCode",
    "responseHeaders",
    "responseTime",
];

pub fn line(text: &str) -> Vec<Span<'static>> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let (end, color) = if text[index..].starts_with("//") {
            (bytes.len(), palette().muted)
        } else if byte == b'"' || byte == b'\'' || byte == b'`' {
            (
                ceil_boundary(text, string_end(bytes, index, byte)),
                palette().green,
            )
        } else if byte.is_ascii_digit() {
            (
                span_while(bytes, index + 1, is_number_byte),
                palette().orange,
            )
        } else if byte.is_ascii_alphabetic() || byte == b'_' {
            let end = span_while(bytes, index, is_word_byte);
            let word = &text[index..end];
            let color = if KEYWORDS.contains(&word) {
                palette().magenta
            } else if BUILTINS.contains(&word) {
                palette().accent
            } else {
                palette().text
            };
            (end, color)
        } else {
            let end = span_while(bytes, index + 1, |b| {
                !matches!(b, b'"' | b'\'' | b'`' | b'/' | b'_') && !b.is_ascii_alphanumeric()
            });
            (ceil_boundary(text, end), palette().subtle)
        };
        spans.push(Span::styled(text[index..end].to_string(), fg(color)));
        index = end;
    }
    spans
}
