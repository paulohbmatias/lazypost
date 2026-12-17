use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::tui::theme::search_match;

pub fn mark(line: Line<'static>, query: &str) -> Line<'static> {
    if query.is_empty() {
        return line;
    }
    let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    let ranges = find_all(&text, query);
    paint(line, &ranges, search_match())
}

pub fn paint(line: Line<'static>, ranges: &[(usize, usize)], overlay: Style) -> Line<'static> {
    if ranges.is_empty() {
        return line;
    }
    let style = line.style;
    let mut spans = Vec::new();
    let mut offset = 0;
    for span in line.spans {
        let content = span.content.to_string();
        let (start, end) = (offset, offset + content.len());
        let mut cursor = start;
        for &(from, to) in ranges
            .iter()
            .filter(|(from, to)| *to > start && *from < end)
        {
            let (from, to) = (from.max(cursor), to.min(end));
            if from > cursor {
                spans.push(Span::styled(
                    content[cursor - start..from - start].to_string(),
                    span.style,
                ));
            }
            spans.push(Span::styled(
                content[from - start..to - start].to_string(),
                span.style.patch(overlay),
            ));
            cursor = to;
        }
        if cursor < end {
            spans.push(Span::styled(
                content[cursor - start..].to_string(),
                span.style,
            ));
        }
        offset = end;
    }
    Line::from(spans).style(style)
}

pub fn contains(text: &str, query: &str) -> bool {
    !query.is_empty()
        && text
            .to_ascii_lowercase()
            .contains(&query.to_ascii_lowercase())
}

fn find_all(text: &str, query: &str) -> Vec<(usize, usize)> {
    let haystack = text.to_ascii_lowercase();
    let needle = query.to_ascii_lowercase();
    let mut ranges = Vec::new();
    let mut from = 0;
    while let Some(found) = haystack[from..].find(&needle) {
        let start = from + found;
        ranges.push((start, start + needle.len()));
        from = start + needle.len();
    }
    ranges
}
