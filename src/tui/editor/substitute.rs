use regex::{Captures, Regex, RegexBuilder};

use super::buffer::Pos;
use super::marks::{SELECTION_END, SELECTION_START};
use super::register::Step;
use super::Editor;

struct Substitution {
    pattern: Regex,
    replacement: Vec<Piece>,
    every: bool,
    count_only: bool,
}

#[derive(Debug, PartialEq)]
enum Piece {
    Text(String),
    Group(usize),
}

fn split(text: &str, separator: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        let last = parts.len() - 1;
        match ch {
            '\\' if chars.peek() == Some(&separator) => {
                parts[last].extend(chars.next());
            }
            '\\' => {
                parts[last].push('\\');
                parts[last].extend(chars.next());
            }
            ch if ch == separator && parts.len() < 3 => parts.push(String::new()),
            ch => parts[last].push(ch),
        }
    }
    parts
}

fn pieces(text: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut literal = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        let group = match ch {
            '&' => Some(0),
            '\\' => match chars.next() {
                Some('n' | 'r') => {
                    literal.push('\n');
                    None
                }
                Some('t') => {
                    literal.push('\t');
                    None
                }
                Some(digit) if digit.is_ascii_digit() => {
                    digit.to_digit(10).map(|digit| digit as usize)
                }
                Some(other) => {
                    literal.push(other);
                    None
                }
                None => None,
            },
            ch => {
                literal.push(ch);
                None
            }
        };
        if let Some(group) = group {
            if !literal.is_empty() {
                pieces.push(Piece::Text(std::mem::take(&mut literal)));
            }
            pieces.push(Piece::Group(group));
        }
    }
    if !literal.is_empty() {
        pieces.push(Piece::Text(literal));
    }
    pieces
}

fn expand(pieces: &[Piece], captures: &Captures) -> String {
    pieces
        .iter()
        .map(|piece| match piece {
            Piece::Text(text) => text.as_str(),
            Piece::Group(index) => captures.get(*index).map_or("", |group| group.as_str()),
        })
        .collect()
}

type Rows = Result<(usize, usize), String>;

impl Editor {
    pub fn substitute(&mut self, command: &str) -> Option<Result<String, String>> {
        let (range, rest) = self.line_range(command)?;
        let rest = rest.strip_prefix('s')?;
        let separator = rest
            .chars()
            .next()
            .filter(|c| c.is_ascii_punctuation() && !matches!(c, '\\' | '"' | '|'))?;
        self.record(Step::Substitute(command.to_string()));
        if self.read_only {
            return Some(Err("read-only here: open the editor with i first".into()));
        }
        let result = range.and_then(|(first, last)| {
            let substitution = self.substitution(&rest[1..], separator)?;
            self.replace_in(first, last, &substitution)
        });
        Some(result)
    }

    fn substitution(&self, text: &str, separator: char) -> Result<Substitution, String> {
        let parts = split(text, separator);
        let part = |index: usize| parts.get(index).map_or("", String::as_str);
        let mut ignore_case = false;
        let mut every = false;
        let mut count_only = false;
        for flag in part(2).trim().chars() {
            match flag {
                'g' => every = true,
                'i' => ignore_case = true,
                'I' => ignore_case = false,
                'n' => count_only = true,
                other => return Err(format!("flag '{other}' is not supported: use g, i, I or n")),
            }
        }
        let pattern = match part(0) {
            "" => regex::escape(self.search_query().ok_or("no previous search to replace")?),
            pattern => pattern.to_string(),
        };
        let pattern = RegexBuilder::new(&pattern)
            .case_insensitive(ignore_case)
            .build()
            .map_err(|error| {
                let text = error.to_string();
                format!("invalid pattern: {}", text.lines().last().unwrap_or(&text))
            })?;
        Ok(Substitution {
            pattern,
            replacement: pieces(part(1)),
            every,
            count_only,
        })
    }

    fn replace_in(
        &mut self,
        first: usize,
        last: usize,
        substitution: &Substitution,
    ) -> Result<String, String> {
        let start = self.snapshot();
        let mut total = 0;
        let mut touched = 0;
        let mut row = first;
        let mut remaining = last + 1 - first;
        let mut cursor = None;
        while remaining > 0 {
            remaining -= 1;
            let line = self.buffer.line(row).to_string();
            let limit = if substitution.every { 0 } else { 1 };
            let mut found = 0;
            let changed = substitution
                .pattern
                .replacen(&line, limit, |captures: &Captures| {
                    found += 1;
                    expand(&substitution.replacement, captures)
                })
                .into_owned();
            if found == 0 {
                row += 1;
                continue;
            }
            total += found;
            touched += 1;
            if substitution.count_only {
                row += 1;
                continue;
            }
            let lines: Vec<&str> = changed.split('\n').collect();
            self.buffer.replace_line(row, lines[0].to_string());
            if lines.len() > 1 {
                self.buffer
                    .insert_lines(row + 1, &format!("{}\n", lines[1..].join("\n")));
            }
            row += lines.len();
            cursor = Some(row - 1);
        }
        if total == 0 {
            return Err("pattern not found".into());
        }
        if let Some(row) = cursor {
            self.set_cursor(Pos::new(row, self.buffer.first_non_blank(row)));
            self.marks.follow(start.buffer.lines(), self.buffer.lines());
            if start.buffer != self.buffer {
                self.history.record(start);
            }
            self.folds.refresh(&self.buffer);
            self.folds.open_containing(row);
            self.keep_cursor_visible();
        }
        let verb = if substitution.count_only {
            "matches"
        } else {
            "substitutions"
        };
        Ok(format!("{total} {verb} on {touched} lines"))
    }

    fn line_range<'a>(&self, command: &'a str) -> Option<(Rows, &'a str)> {
        let last_row = self.buffer.last_row();
        if let Some(rest) = command.strip_prefix('%') {
            return Some((Ok((0, last_row)), rest));
        }
        let (first, rest) = self.line_address(command);
        let Some(first) = first else {
            let row = self.cursor.row;
            return Some((Ok((row, row)), rest));
        };
        let (second, rest) = match rest.strip_prefix(',') {
            Some(rest) => match self.line_address(rest) {
                (Some(second), rest) => (second, rest),
                (None, rest) => (Ok(self.cursor.row), rest),
            },
            None => (first.clone(), rest),
        };
        let range = first.and_then(|first| {
            let second = second?;
            Ok((
                first.min(second).min(last_row),
                first.max(second).min(last_row),
            ))
        });
        Some((range, rest))
    }

    fn line_address<'a>(&self, text: &'a str) -> (Option<Result<usize, String>>, &'a str) {
        let mut chars = text.chars();
        match chars.next() {
            Some('.') => (Some(Ok(self.cursor.row)), &text[1..]),
            Some('$') => (Some(Ok(self.buffer.last_row())), &text[1..]),
            Some('\'') => {
                let Some(name) = chars.next() else {
                    return (Some(Err("incomplete range".into())), "");
                };
                let row = self
                    .marks
                    .get(name)
                    .map(|pos| pos.row)
                    .ok_or_else(|| match name {
                        SELECTION_START | SELECTION_END => "nothing was selected yet".to_string(),
                        name => format!("mark {name} is not set"),
                    });
                (Some(row), &text[1 + name.len_utf8()..])
            }
            Some(c) if c.is_ascii_digit() => {
                let digits = text.chars().take_while(char::is_ascii_digit).count();
                let line: usize = text[..digits].parse().unwrap_or(usize::MAX);
                (Some(Ok(line.saturating_sub(1))), &text[digits..])
            }
            _ => (None, text),
        }
    }
}
