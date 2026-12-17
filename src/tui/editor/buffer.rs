#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    pub row: usize,
    pub col: usize,
}

impl Pos {
    pub const fn new(row: usize, col: usize) -> Pos {
        Pos { row, col }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buffer {
    lines: Vec<String>,
}

fn byte_index(line: &str, col: usize) -> usize {
    line.char_indices()
        .nth(col)
        .map_or(line.len(), |(index, _)| index)
}

impl Buffer {
    pub fn from_text(text: &str) -> Buffer {
        let mut lines: Vec<String> = text
            .split('\n')
            .map(|line| line.trim_end_matches('\r').to_string())
            .collect();
        if lines.len() > 1 && lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        Buffer { lines }
    }

    pub fn text(&self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn line(&self, row: usize) -> &str {
        self.lines.get(row).map_or("", String::as_str)
    }

    pub fn line_len(&self, row: usize) -> usize {
        self.line(row).chars().count()
    }

    pub fn last_row(&self) -> usize {
        self.lines.len() - 1
    }

    pub fn char_at(&self, pos: Pos) -> Option<char> {
        self.line(pos.row).chars().nth(pos.col)
    }

    pub fn first_non_blank(&self, row: usize) -> usize {
        self.line(row)
            .chars()
            .take_while(|c| c.is_whitespace())
            .count()
    }

    pub fn indent(&self, row: usize) -> String {
        self.line(row)
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect()
    }

    pub fn clamp(&self, pos: Pos, allow_past_end: bool) -> Pos {
        let row = pos.row.min(self.last_row());
        let len = self.line_len(row);
        let max = if allow_past_end {
            len
        } else {
            len.saturating_sub(1)
        };
        Pos::new(row, pos.col.min(max))
    }

    pub fn end_of_buffer(&self) -> Pos {
        Pos::new(self.last_row(), self.line_len(self.last_row()))
    }

    pub fn slice(&self, start: Pos, end: Pos) -> String {
        if start >= end {
            return String::new();
        }
        if start.row == end.row {
            return self
                .line(start.row)
                .chars()
                .skip(start.col)
                .take(end.col - start.col)
                .collect();
        }
        let mut text: String = self.line(start.row).chars().skip(start.col).collect();
        for row in start.row + 1..end.row {
            text.push('\n');
            text.push_str(self.line(row));
        }
        text.push('\n');
        text.extend(self.line(end.row).chars().take(end.col));
        text
    }

    pub fn insert(&mut self, pos: Pos, text: &str) -> Pos {
        let pos = self.clamp(pos, true);
        let line = &self.lines[pos.row];
        let split = byte_index(line, pos.col);
        let tail = line[split..].to_string();
        let head = line[..split].to_string();
        let mut pieces = text.split('\n');
        let first = pieces.next().unwrap_or_default();
        let rest: Vec<&str> = pieces.collect();
        if rest.is_empty() {
            self.lines[pos.row] = format!("{head}{first}{tail}");
            return Pos::new(pos.row, pos.col + first.chars().count());
        }
        self.lines[pos.row] = format!("{head}{first}");
        let last_index = rest.len() - 1;
        let end_col = rest[last_index].chars().count();
        let mut new_lines: Vec<String> = rest.iter().map(|piece| piece.to_string()).collect();
        new_lines[last_index].push_str(&tail);
        let end_row = pos.row + rest.len();
        self.lines.splice(pos.row + 1..pos.row + 1, new_lines);
        Pos::new(end_row, end_col)
    }

    pub fn delete(&mut self, start: Pos, end: Pos) -> String {
        if start >= end {
            return String::new();
        }
        let removed = self.slice(start, end);
        let head_line = &self.lines[start.row];
        let head = head_line[..byte_index(head_line, start.col)].to_string();
        let tail_line = &self.lines[end.row];
        let tail = tail_line[byte_index(tail_line, end.col)..].to_string();
        self.lines
            .splice(start.row..=end.row, [format!("{head}{tail}")]);
        removed
    }

    pub fn line_block(&self, first: usize, last: usize) -> String {
        let mut text = self.lines[first..=last].join("\n");
        text.push('\n');
        text
    }

    pub fn delete_lines(&mut self, first: usize, last: usize) -> String {
        let removed = self.line_block(first, last);
        self.lines.drain(first..=last);
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        removed
    }

    pub fn insert_lines(&mut self, row: usize, text: &str) {
        let body = text.strip_suffix('\n').unwrap_or(text);
        let lines: Vec<String> = body.split('\n').map(str::to_string).collect();
        let row = row.min(self.lines.len());
        self.lines.splice(row..row, lines);
    }

    pub fn replace_line(&mut self, row: usize, text: String) {
        self.lines[row] = text;
    }

    pub fn set_text(&mut self, text: &str) {
        *self = Buffer::from_text(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_single_trailing_newline() {
        let buffer = Buffer::from_text("a\nb\n");
        assert_eq!(buffer.lines(), ["a", "b"]);
        assert_eq!(buffer.text(), "a\nb\n");
        assert_eq!(Buffer::from_text("").lines(), [""]);
    }

    #[test]
    fn inserts_and_deletes_across_lines() {
        let mut buffer = Buffer::from_text("héllo world");
        let end = buffer.insert(Pos::new(0, 5), " big\nnew");
        assert_eq!(buffer.lines(), ["héllo big", "new world"]);
        assert_eq!(end, Pos::new(1, 3));
        assert_eq!(buffer.delete(Pos::new(0, 5), Pos::new(1, 3)), " big\nnew");
        assert_eq!(buffer.lines(), ["héllo world"]);
    }

    #[test]
    fn line_operations() {
        let mut buffer = Buffer::from_text("a\nb\nc");
        assert_eq!(buffer.delete_lines(0, 1), "a\nb\n");
        buffer.insert_lines(1, "x\ny\n");
        assert_eq!(buffer.lines(), ["c", "x", "y"]);
        buffer.delete_lines(0, 2);
        assert_eq!(buffer.lines(), [""]);
    }
}
