use super::buffer::{Buffer, Pos};
use super::fold;
use super::Editor;
use crate::vars::placeholders;

fn quoted_spans(line: &str) -> Vec<(usize, usize)> {
    let chars: Vec<char> = line.chars().collect();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] != '"' {
            index += 1;
            continue;
        }
        let open = index;
        index += 1;
        while index < chars.len() && chars[index] != '"' {
            if chars[index] == '\\' {
                index += 1;
            }
            index += 1;
        }
        if index < chars.len() {
            spans.push((open, index));
        }
        index += 1;
    }
    spans
}

fn chars(line: &str, start: usize, end: usize) -> String {
    line.chars().skip(start).take(end - start).collect()
}

fn unquote(text: &str) -> String {
    let trimmed = text.trim().trim_end_matches(',').trim();
    if trimmed.starts_with('"') {
        if let Ok(value) = serde_json::from_str::<String>(trimmed) {
            return value;
        }
    }
    trimmed.to_string()
}

fn block(buffer: &Buffer, start: usize, end: usize) -> String {
    let indent = buffer.line(start).chars().take_while(|c| *c == ' ').count();
    (start..=end)
        .map(|row| {
            let line = buffer.line(row);
            let strip = line.chars().take_while(|c| *c == ' ').count().min(indent);
            line.chars().skip(strip).collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end_matches(',')
        .to_string()
}

fn key_end(line: &str, spans: &[(usize, usize)]) -> Option<usize> {
    let &(_, close) = spans.first()?;
    let after: String = line.chars().skip(close + 1).collect();
    let rest = after.trim_start();
    rest.starts_with(':')
        .then(|| close + 1 + (after.chars().count() - rest.chars().count()) + 1)
}

pub fn value_at(buffer: &Buffer, cursor: Pos) -> Option<String> {
    let line = buffer.line(cursor.row);
    let spans = quoted_spans(line);
    let key = key_end(line, &spans);
    if let Some(&(open, close)) = spans
        .iter()
        .find(|(open, close)| *open <= cursor.col && cursor.col <= *close)
    {
        if key.is_none_or(|end| open >= end) {
            return Some(unquote(&chars(line, open, close + 1)));
        }
    }
    let folded = fold::ranges(buffer)
        .into_iter()
        .find(|range| range.start == cursor.row);
    if let Some(range) = folded {
        let text = block(buffer, range.start, range.end);
        return Some(match key {
            Some(_) => text
                .split_once(':')
                .map_or(text.clone(), |(_, value)| value.trim_start().to_string()),
            None => text,
        });
    }
    let value: String = match key {
        Some(end) => line.chars().skip(end).collect(),
        None => line.to_string(),
    };
    let value = unquote(&value);
    (!value.is_empty()).then_some(value)
}

pub fn variable_at(line: &str, col: usize) -> Option<String> {
    let offset = line.char_indices().nth(col)?.0;
    placeholders(line)
        .into_iter()
        .find(|found| (found.start..found.end).contains(&offset))
        .map(|found| found.name.to_string())
}

impl Editor {
    pub(super) fn hover_variable(&self) -> Option<String> {
        variable_at(self.buffer.line(self.cursor.row), self.cursor.col)
    }

    pub(super) fn hover_text(&self) -> Option<String> {
        value_at(&self.buffer, self.cursor).filter(|text| !text.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str =
        "{\n  \"token\": \"eyJh\\u0041bc\",\n  \"user\": {\n    \"id\": 7\n  },\n  \"n\": 42\n}";

    fn at(row: usize, col: usize) -> String {
        value_at(&Buffer::from_text(JSON), Pos::new(row, col)).unwrap()
    }

    #[test]
    fn reads_the_string_under_the_cursor_unescaped() {
        assert_eq!(at(1, 14), "eyJhAbc");
        assert_eq!(at(1, 4), "eyJhAbc");
    }

    #[test]
    fn finds_the_variable_under_the_cursor() {
        let line = "é {{ base_url }}/{{id}}";
        assert_eq!(variable_at(line, 1), None);
        assert_eq!(variable_at(line, 2).as_deref(), Some("base_url"));
        assert_eq!(variable_at(line, 15).as_deref(), Some("base_url"));
        assert_eq!(variable_at(line, 16), None);
        assert_eq!(variable_at(line, 20).as_deref(), Some("id"));
        assert_eq!(variable_at("", 0), None);
    }

    #[test]
    fn a_key_shows_its_value_and_objects_show_their_block() {
        assert_eq!(at(2, 4), "{\n  \"id\": 7\n}");
        assert_eq!(at(5, 3), "42");
        assert_eq!(at(5, 0), "42");
    }
}
