use super::buffer::{Buffer, Pos};
use super::motion::match_pair;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextObject {
    pub kind: ObjectKind,
    pub around: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    Word { big: bool },
    Quote(char),
    Pair(char, char),
}

impl ObjectKind {
    pub fn from_key(key: char) -> Option<ObjectKind> {
        Some(match key {
            'w' => ObjectKind::Word { big: false },
            'W' => ObjectKind::Word { big: true },
            '"' | '\'' | '`' => ObjectKind::Quote(key),
            '(' | ')' | 'b' => ObjectKind::Pair('(', ')'),
            '{' | '}' | 'B' => ObjectKind::Pair('{', '}'),
            '[' | ']' => ObjectKind::Pair('[', ']'),
            '<' | '>' => ObjectKind::Pair('<', '>'),
            _ => return None,
        })
    }
}

pub fn select(buffer: &Buffer, cursor: Pos, object: TextObject) -> Option<(Pos, Pos)> {
    match object.kind {
        ObjectKind::Word { big } => word(buffer, cursor, big, object.around),
        ObjectKind::Quote(quote) => quoted(buffer, cursor, quote, object.around),
        ObjectKind::Pair(open, close) => pair(buffer, cursor, open, close, object.around),
    }
}

fn word(buffer: &Buffer, cursor: Pos, big: bool, around: bool) -> Option<(Pos, Pos)> {
    let chars: Vec<char> = buffer.line(cursor.row).chars().collect();
    if chars.is_empty() {
        return None;
    }
    let col = cursor.col.min(chars.len() - 1);
    let group = |c: char| -> u8 {
        if c.is_whitespace() {
            0
        } else if big || c.is_alphanumeric() || c == '_' {
            1
        } else {
            2
        }
    };
    let target = group(chars[col]);
    let mut start = col;
    while start > 0 && group(chars[start - 1]) == target {
        start -= 1;
    }
    let mut end = col + 1;
    while end < chars.len() && group(chars[end]) == target {
        end += 1;
    }
    if around && target != 0 {
        let trailing = end;
        while end < chars.len() && chars[end].is_whitespace() {
            end += 1;
        }
        if end == trailing {
            while start > 0 && chars[start - 1].is_whitespace() {
                start -= 1;
            }
        }
    }
    Some((Pos::new(cursor.row, start), Pos::new(cursor.row, end)))
}

fn quoted(buffer: &Buffer, cursor: Pos, quote: char, around: bool) -> Option<(Pos, Pos)> {
    let chars: Vec<char> = buffer.line(cursor.row).chars().collect();
    let positions: Vec<usize> = chars
        .iter()
        .enumerate()
        .filter(|(i, c)| **c == quote && (*i == 0 || chars[i - 1] != '\\'))
        .map(|(i, _)| i)
        .collect();
    let (open, close) = positions
        .chunks(2)
        .filter(|pair| pair.len() == 2)
        .map(|pair| (pair[0], pair[1]))
        .find(|&(open, close)| cursor.col >= open && cursor.col <= close)
        .or_else(|| {
            positions
                .chunks(2)
                .filter(|pair| pair.len() == 2)
                .map(|pair| (pair[0], pair[1]))
                .find(|&(open, _)| open > cursor.col)
        })?;
    let row = cursor.row;
    Some(if around {
        (Pos::new(row, open), Pos::new(row, close + 1))
    } else {
        (Pos::new(row, open + 1), Pos::new(row, close))
    })
}

fn pair(buffer: &Buffer, cursor: Pos, open: char, close: char, around: bool) -> Option<(Pos, Pos)> {
    let mut depth = 0usize;
    let mut pos = cursor;
    let start = loop {
        match buffer.char_at(pos) {
            Some(c) if c == open && depth == 0 => break pos,
            Some(c) if c == open => depth -= 1,
            Some(c) if c == close && pos != cursor => depth += 1,
            _ => {}
        }
        if pos.col > 0 {
            pos.col -= 1;
        } else if pos.row > 0 {
            pos.row -= 1;
            pos.col = buffer.line_len(pos.row);
        } else {
            return None;
        }
    };
    let end = if open == '<' {
        let line: Vec<char> = buffer.line(start.row).chars().collect();
        Pos::new(
            start.row,
            (start.col..line.len()).find(|&i| line[i] == close)?,
        )
    } else {
        match_pair(buffer, start)?
    };
    if end < cursor {
        return None;
    }
    Some(if around {
        (start, Pos::new(end.row, end.col + 1))
    } else {
        let inner_start = if start.col + 1 >= buffer.line_len(start.row) && start.row < end.row {
            Pos::new(start.row + 1, 0)
        } else {
            Pos::new(start.row, start.col + 1)
        };
        (inner_start, end)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(text: &str, col: usize, key: char, around: bool) -> String {
        let buffer = Buffer::from_text(text);
        let object = TextObject {
            kind: ObjectKind::from_key(key).unwrap(),
            around,
        };
        let (start, end) = select(&buffer, Pos::new(0, col), object).unwrap();
        buffer.slice(start, end)
    }

    #[test]
    fn selects_objects() {
        assert_eq!(pick("name: maria silva", 8, 'w', false), "maria");
        assert_eq!(pick("name: maria silva", 8, 'w', true), "maria ");
        assert_eq!(pick("url: \"{{base}}/x\"", 9, '"', false), "{{base}}/x");
        assert_eq!(pick("url: \"{{base}}/x\"", 0, '"', true), "\"{{base}}/x\"");
        assert_eq!(pick("tags: [a, [b], c]", 8, '[', false), "a, [b], c");
        assert_eq!(pick("tags: [a, [b], c]", 11, ']', true), "[b]");
        assert_eq!(pick("f(x(y))", 4, 'b', false), "y");
    }
}
