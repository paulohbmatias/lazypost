use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::script;
use crate::tui::theme::{bold, fg, palette};
use crate::vars::{placeholders, Vars};

pub fn document(text: &str, vars: Option<&Vars>) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut block_indent: Option<usize> = None;
    for raw in text.lines() {
        let indent = raw.len() - raw.trim_start().len();
        if let Some(parent) = block_indent {
            if raw.trim().is_empty() || indent > parent {
                lines.push(Line::from(script::line(raw)));
                continue;
            }
            block_indent = None;
        }
        let (line, opens_block) = mapping_line(raw, indent, vars);
        if opens_block {
            block_indent = Some(indent);
        }
        lines.push(line);
    }
    lines
}

fn mapping_line(raw: &str, indent: usize, vars: Option<&Vars>) -> (Line<'static>, bool) {
    let trimmed = &raw[indent..];
    if trimmed.starts_with('#') {
        return (
            Line::styled(
                raw.to_string(),
                fg(palette().muted).add_modifier(Modifier::ITALIC),
            ),
            false,
        );
    }
    let mut spans = vec![Span::raw(raw[..indent].to_string())];
    let mut rest = trimmed;
    if let Some(item) = rest.strip_prefix("- ") {
        spans.push(Span::styled("- ", fg(palette().subtle)));
        rest = item;
    }
    let mut opens_block = false;
    match split_key(rest) {
        Some((key, value)) => {
            spans.push(Span::styled(
                key.to_string(),
                bold(if indent == 0 {
                    palette().magenta
                } else {
                    palette().accent
                }),
            ));
            spans.push(Span::styled(":", fg(palette().subtle)));
            let marker = value.trim();
            if marker.starts_with('|') || marker.starts_with('>') {
                opens_block = true;
                spans.push(Span::styled(value.to_string(), fg(palette().muted)));
            } else {
                spans.extend(value_spans(value, vars));
            }
        }
        None => spans.extend(value_spans(rest, vars)),
    }
    (Line::from(spans), opens_block)
}

fn split_key(text: &str) -> Option<(&str, &str)> {
    let index = match text.find(": ") {
        Some(index) => index,
        None if text.ends_with(':') => text.len() - 1,
        None => return None,
    };
    let key = &text[..index];
    let valid = !key.is_empty() && !key.contains(['{', '[', '"', '\'', '#']);
    valid.then(|| (key, &text[index + 1..]))
}

fn value_spans(value: &str, vars: Option<&Vars>) -> Vec<Span<'static>> {
    let scalar = value.trim();
    let is_literal =
        scalar.parse::<f64>().is_ok() || matches!(scalar, "true" | "false" | "null" | "~");
    with_placeholders(
        value,
        fg(if is_literal {
            palette().orange
        } else {
            palette().green
        }),
        vars,
    )
}

pub fn with_placeholders(text: &str, base: Style, vars: Option<&Vars>) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut last = 0;
    for placeholder in placeholders(text) {
        if placeholder.start > last {
            spans.push(Span::styled(
                text[last..placeholder.start].to_string(),
                base,
            ));
        }
        let known = vars.is_none_or(|v| v.is_known(placeholder.name));
        let style = if known {
            bold(palette().cyan)
        } else {
            bold(palette().red).add_modifier(Modifier::UNDERLINED)
        };
        spans.push(Span::styled(
            text[placeholder.start..placeholder.end].to_string(),
            style,
        ));
        last = placeholder.end;
    }
    if last < text.len() {
        spans.push(Span::styled(text[last..].to_string(), base));
    }
    spans
}
