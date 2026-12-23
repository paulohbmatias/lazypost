use crate::tui::editor::Pos;

pub const ITEM: &str = "[]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Key,
    Value,
    Item,
    Block { header: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub path: Vec<String>,
    pub slot: Slot,
    pub start: usize,
    pub quote: Option<char>,
    pub siblings: Vec<(String, String)>,
    pub flow: bool,
}

impl Place {
    pub fn keys(&self) -> Vec<&str> {
        self.path.iter().map(String::as_str).collect()
    }

    pub fn sibling(&self, name: &str) -> Option<&str> {
        self.siblings
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Debug, Clone)]
struct Row {
    dashes: Vec<usize>,
    column: usize,
    key: Option<String>,
    value_column: usize,
    value: String,
}

fn unquote(text: &str) -> String {
    let text = text.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = text.strip_prefix(quote) {
            return inner.strip_suffix(quote).unwrap_or(inner).to_string();
        }
    }
    text.to_string()
}

fn key_end(chars: &[char]) -> Option<usize> {
    let ends = |index: usize| {
        chars[index] == ':' && chars.get(index + 1).is_none_or(|next| next.is_whitespace())
    };
    match chars.first()? {
        quote @ ('"' | '\'') => {
            let close = (1..chars.len()).find(|&i| chars[i] == *quote)?;
            (close + 1..chars.len()).find(|&i| ends(i))
        }
        '{' | '[' | '#' => None,
        _ => (0..chars.len()).find(|&i| ends(i)),
    }
}

fn parse_row(line: &str) -> Option<Row> {
    let chars: Vec<char> = line.chars().collect();
    let mut column = chars.iter().position(|c| !c.is_whitespace())?;
    let mut dashes = Vec::new();
    while chars.get(column) == Some(&'-')
        && chars
            .get(column + 1)
            .is_none_or(|next| next.is_whitespace())
    {
        dashes.push(column);
        column += 1;
        while chars.get(column).is_some_and(|c| c.is_whitespace()) {
            column += 1;
        }
    }
    if chars.get(column) == Some(&'#') {
        return None;
    }
    let content = &chars[column..];
    let (key, value_start) = match key_end(content) {
        Some(end) => (
            Some(unquote(&content[..end].iter().collect::<String>())),
            column + end + 1,
        ),
        None => (None, column),
    };
    let value_column = value_start
        + chars[value_start..]
            .iter()
            .take_while(|c| c.is_whitespace())
            .count();
    Some(Row {
        dashes,
        column,
        key,
        value_column,
        value: chars[value_column..].iter().collect(),
    })
}

fn opens_block(row: &Row) -> bool {
    let marker = row.value.trim();
    let mut chars = marker.chars();
    matches!(chars.next(), Some('|' | '>'))
        && marker.len() <= 3
        && chars.all(|c| matches!(c, '-' | '+' | '0'..='9'))
}

struct Document {
    rows: Vec<Option<Row>>,
    headers: Vec<Option<usize>>,
}

fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}

impl Document {
    fn read(lines: &[String]) -> Document {
        let mut rows = Vec::with_capacity(lines.len());
        let mut headers = Vec::with_capacity(lines.len());
        let mut block: Option<(usize, usize)> = None;
        for (index, line) in lines.iter().enumerate() {
            if let Some((header, indent)) = block {
                if line.trim().is_empty() || indent_of(line) > indent {
                    rows.push(None);
                    headers.push(Some(header));
                    continue;
                }
                block = None;
            }
            let row = parse_row(line);
            if row.as_ref().is_some_and(opens_block) {
                block = Some((index, indent_of(line)));
            }
            rows.push(row);
            headers.push(None);
        }
        Document { rows, headers }
    }

    fn climb(&self, row: usize, mut column: usize, dashes: &[usize]) -> Vec<String> {
        let mut path = Vec::new();
        let mut in_list = false;
        let enter_items = |path: &mut Vec<String>, column: &mut usize, dashes: &[usize]| {
            let mut entered = false;
            for dash in dashes.iter().rev() {
                if *dash < *column {
                    path.push(ITEM.to_string());
                    *column = *dash;
                    entered = true;
                }
            }
            entered
        };
        in_list |= enter_items(&mut path, &mut column, dashes);
        for above in self.rows[..row].iter().rev().flatten() {
            if column == 0 && !in_list {
                break;
            }
            let holds = above.column < column || (in_list && above.column == column);
            if let (Some(key), true) = (&above.key, holds) {
                path.push(key.clone());
                column = above.column;
                in_list = false;
            }
            in_list |= enter_items(&mut path, &mut column, &above.dashes);
        }
        path.reverse();
        path
    }

    fn siblings(&self, row: usize, column: usize, starts_item: bool) -> Vec<(String, String)> {
        let mut found = Vec::new();
        let mut take = |row: &Row| {
            if let (Some(key), true) = (&row.key, row.column == column) {
                found.push((key.clone(), unquote(&row.value)));
            }
        };
        if !starts_item {
            for above in self.rows[..row].iter().rev().flatten() {
                if above.column < column {
                    break;
                }
                take(above);
                if above.column == column && !above.dashes.is_empty() {
                    break;
                }
            }
        }
        for below in self.rows[(row + 1).min(self.rows.len())..].iter().flatten() {
            if below.column < column || below.dashes.iter().any(|dash| *dash < column) {
                break;
            }
            take(below);
        }
        found
    }
}

#[derive(Default)]
struct Frame {
    is_map: bool,
    key: Option<String>,
    keys: Vec<(String, String)>,
}

fn flow(chars: &[char], offset: usize, parent: &[String]) -> Option<Place> {
    let mut stack: Vec<Frame> = Vec::new();
    let mut start: Option<usize> = None;
    let mut quote: Option<char> = None;
    let mut closed = false;
    let text = |from: Option<usize>, to: usize| -> String {
        unquote(&chars[from.unwrap_or(to)..to].iter().collect::<String>())
    };
    for (index, c) in chars.iter().copied().enumerate() {
        if let Some(open) = quote {
            if c == open {
                quote = None;
                closed = true;
            }
            continue;
        }
        match c {
            '{' | '[' => {
                stack.push(Frame {
                    is_map: c == '{',
                    ..Frame::default()
                });
                (start, closed) = (None, false);
            }
            '}' | ']' => {
                stack.pop()?;
                (start, closed) = (None, true);
            }
            ',' => {
                let value = text(start, index);
                let frame = stack.last_mut()?;
                if let Some(key) = frame.key.take() {
                    frame.keys.push((key, value));
                }
                (start, closed) = (None, false);
            }
            ':' if stack.last().is_some_and(|f| f.is_map && f.key.is_none())
                && chars.get(index + 1).is_none_or(|next| next.is_whitespace()) =>
            {
                stack.last_mut()?.key = Some(text(start, index));
                (start, closed) = (None, false);
            }
            '"' | '\'' if start.is_none() => {
                (start, quote) = (Some(index), Some(c));
            }
            c if !c.is_whitespace() && start.is_none() => start = Some(index),
            _ => {}
        }
    }
    let top = stack.last()?;
    if closed {
        return None;
    }
    let slot = match (top.is_map, &top.key) {
        (true, None) => Slot::Key,
        (true, Some(_)) => Slot::Value,
        (false, _) => Slot::Item,
    };
    let mut path = parent.to_vec();
    for frame in &stack {
        if !frame.is_map {
            path.push(ITEM.to_string());
        }
        path.extend(frame.key.clone());
    }
    let start = start.unwrap_or(chars.len()) + usize::from(quote.is_some());
    Some(Place {
        path,
        slot,
        start: offset + start,
        quote,
        siblings: top.keys.clone(),
        flow: true,
    })
}

fn scalar_start(chars: &[char], column: usize) -> Option<(usize, Option<char>)> {
    match chars.get(column) {
        Some(quote @ ('"' | '\'')) => {
            let closed = chars[column + 1..].contains(quote);
            (!closed).then_some((column + 1, Some(*quote)))
        }
        _ => Some((column, None)),
    }
}

pub fn locate(lines: &[String], cursor: Pos) -> Option<Place> {
    let line = lines.get(cursor.row)?;
    let before: String = line.chars().take(cursor.col).collect();
    let document = Document::read(lines);
    let is_blank = before.trim().is_empty();
    if let Some(header) = document.headers[cursor.row] {
        let indent = indent_of(&lines[header]);
        if !line.trim().is_empty() || cursor.col > indent {
            let row = document.rows[header].as_ref()?;
            let mut path = document.climb(header, row.column, &row.dashes);
            path.extend(row.key.clone());
            return Some(Place {
                path,
                slot: Slot::Block { header },
                start: cursor.col,
                quote: None,
                siblings: Vec::new(),
                flow: false,
            });
        }
    }
    if is_blank {
        if !line.trim().is_empty() {
            return None;
        }
        return Some(Place {
            path: document.climb(cursor.row, cursor.col, &[]),
            slot: Slot::Key,
            start: cursor.col,
            quote: None,
            siblings: document.siblings(cursor.row, cursor.col, false),
            flow: false,
        });
    }
    let row = parse_row(&before)?;
    let chars: Vec<char> = before.chars().collect();
    let mut path = document.climb(cursor.row, row.column, &row.dashes);
    let siblings = document.siblings(cursor.row, row.column, !row.dashes.is_empty());
    let has_key = row.key.is_some();
    path.extend(row.key.clone());
    let value = &chars[row.value_column..];
    if matches!(value.first(), Some('{' | '[')) && !value.starts_with(&['{', '{']) {
        return flow(value, row.value_column, &path);
    }
    let (start, quote) = scalar_start(&chars, row.value_column)?;
    if has_key && chars.get(row.value_column - 1) == Some(&':') {
        return None;
    }
    let comment = quote.is_none()
        && value
            .windows(2)
            .any(|pair| pair[0].is_whitespace() && pair[1] == '#');
    if comment || (quote.is_none() && opens_block(&row)) {
        return None;
    }
    Some(Place {
        path,
        slot: match (has_key, row.dashes.is_empty()) {
            (true, _) => Slot::Value,
            (false, true) => Slot::Key,
            (false, false) => Slot::Item,
        },
        start,
        quote,
        siblings,
        flow: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(text: &str) -> Option<Place> {
        let mut cursor = None;
        let lines: Vec<String> = text
            .split('\n')
            .enumerate()
            .map(|(row, line)| match line.find('^') {
                Some(at) => {
                    cursor = Some(Pos::new(row, line[..at].chars().count()));
                    line.replace('^', "")
                }
                None => line.to_string(),
            })
            .collect();
        locate(&lines, cursor.expect("a cursor"))
    }

    fn found(text: &str) -> (String, Slot) {
        let place = place(text).expect("a place");
        (place.path.join("."), place.slot)
    }

    #[test]
    fn follows_the_indentation() {
        assert_eq!(found("me^"), (String::new(), Slot::Key));
        assert_eq!(found("url: x\nmethod: ^"), ("method".into(), Slot::Value));
        assert_eq!(found("auth:\n  ba^"), ("auth".into(), Slot::Key));
        assert_eq!(
            found("auth:\n  basic:\n    username: x\n    ^\nurl: y"),
            ("auth.basic".into(), Slot::Key)
        );
        assert_eq!(found("auth:\n  basic:\n^"), (String::new(), Slot::Key));
        assert!(place("method:^").is_none());
        assert!(place("method: GET # no^").is_none());
        assert!(place("# not^").is_none());
        assert!(place("name: \"done\"^").is_none());
    }

    #[test]
    fn enters_lists_and_flow_collections() {
        assert_eq!(
            found("headers:\n  - key: A\n    va^"),
            ("headers.[]".into(), Slot::Key)
        );
        assert_eq!(
            found("headers:\n- key: A\n- key: ^"),
            ("headers.[].key".into(), Slot::Value)
        );
        assert_eq!(
            found("grpc:\n  protos:\n    - ap^"),
            ("grpc.protos.[]".into(), Slot::Item)
        );
        assert_eq!(
            found("auth: { basic: { username: x, pa^"),
            ("auth.basic".into(), Slot::Key)
        );
        assert_eq!(
            found("body:\n  json: { user: \"{{na^"),
            ("body.json.user".into(), Slot::Value)
        );
        assert_eq!(found("tags: [a, ^"), ("tags.[]".into(), Slot::Item));
        assert!(place("auth: { none: true }^").is_none());
        assert_eq!(found("url: {{ba^"), ("url".into(), Slot::Value));
    }

    #[test]
    fn knows_blocks_from_what_follows_them() {
        let script = "scripts:\n  post: |\n    const a = {\n      b: 1\n    ^\n\nurl: x";
        assert_eq!(
            found(script),
            ("scripts.post".into(), Slot::Block { header: 1 })
        );
        assert_eq!(
            found("scripts:\n  post: |\n    x: 1\n  ^"),
            ("scripts".into(), Slot::Key)
        );
        assert_eq!(
            found("scripts:\n  post: |\n    x: 1\nur^"),
            (String::new(), Slot::Key)
        );
    }

    #[test]
    fn lists_the_neighbours() {
        let names = |text: &str| -> Vec<String> {
            let place = place(text).unwrap();
            place.siblings.into_iter().map(|(key, _)| key).collect()
        };
        assert_eq!(
            names("name: a\nauth:\n  bearer: x\n^\nurl: y"),
            ["auth", "name", "url"]
        );
        assert_eq!(
            names("headers:\n  - key: A\n    value: b\n    ^\n  - key: C"),
            ["value", "key"]
        );
        assert_eq!(names("auth: { basic: { username: x, ^"), ["username"]);
        let place = place("headers:\n  - key: Accept\n    value: ^").unwrap();
        assert_eq!(place.sibling("key"), Some("Accept"));
    }
}
