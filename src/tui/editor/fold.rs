use std::collections::BTreeSet;

use super::buffer::Buffer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldCommand {
    Toggle,
    Open,
    Close,
    CloseAll,
    OpenAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: usize,
    pub end: usize,
}

impl Range {
    fn contains(&self, row: usize) -> bool {
        self.start <= row && row <= self.end
    }

    pub fn len(&self) -> usize {
        self.end - self.start + 1
    }
}

#[derive(Debug, Default, Clone)]
pub struct Folds {
    ranges: Vec<Range>,
    closed: BTreeSet<usize>,
    hidden: Vec<Range>,
}

fn indent_of(line: &str) -> Option<usize> {
    let trimmed = line.trim_start();
    (!trimmed.is_empty()).then(|| line.chars().count() - trimmed.chars().count())
}

fn closes(line: &str) -> bool {
    matches!(line.trim_start().chars().next(), Some('}' | ']'))
}

pub fn ranges(buffer: &Buffer) -> Vec<Range> {
    let mut found = Vec::new();
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut last_text = 0;
    for row in 0..buffer.len() {
        let line = buffer.line(row);
        let Some(indent) = indent_of(line) else {
            continue;
        };
        while let Some(&(start, level)) = open.last() {
            if level < indent {
                break;
            }
            open.pop();
            let end = if level == indent && closes(line) {
                row
            } else {
                last_text
            };
            if end > start {
                found.push(Range { start, end });
            }
        }
        open.push((row, indent));
        last_text = row;
    }
    while let Some((start, _)) = open.pop() {
        if last_text > start {
            found.push(Range {
                start,
                end: last_text,
            });
        }
    }
    found.sort_by_key(|range| (range.start, std::cmp::Reverse(range.end)));
    found
}

impl Folds {
    pub fn refresh(&mut self, buffer: &Buffer) {
        self.ranges = ranges(buffer);
        let starts: BTreeSet<usize> = self.ranges.iter().map(|range| range.start).collect();
        self.closed.retain(|start| starts.contains(start));
        self.rebuild_hidden();
    }

    fn range_at(&self, start: usize) -> Option<Range> {
        self.ranges
            .binary_search_by_key(&start, |range| range.start)
            .ok()
            .map(|index| self.ranges[index])
    }

    fn innermost(&self, row: usize) -> Option<Range> {
        self.ranges
            .iter()
            .filter(|range| range.contains(row))
            .max_by_key(|range| range.start)
            .copied()
    }

    fn rebuild_hidden(&mut self) {
        let mut hidden: Vec<Range> = Vec::new();
        for start in &self.closed {
            let Some(range) = self.range_at(*start) else {
                continue;
            };
            if hidden
                .last()
                .is_some_and(|outer| outer.contains(range.start))
            {
                continue;
            }
            hidden.push(range);
        }
        self.hidden = hidden;
    }

    pub fn has_closed(&self) -> bool {
        !self.hidden.is_empty()
    }

    pub fn closed_at(&self, row: usize) -> Option<Range> {
        let index = self.hidden.partition_point(|range| range.start < row);
        self.hidden
            .get(index)
            .filter(|range| range.start == row)
            .copied()
    }

    pub fn hidden_by(&self, row: usize) -> Option<Range> {
        let index = self.hidden.partition_point(|range| range.start < row);
        index
            .checked_sub(1)
            .map(|index| self.hidden[index])
            .filter(|range| range.contains(row))
    }

    pub fn visible_row(&self, row: usize) -> usize {
        self.hidden_by(row).map_or(row, |range| range.start)
    }

    pub fn last_row_of(&self, row: usize) -> usize {
        self.closed_at(row).map_or(row, |range| range.end)
    }

    pub fn next_visible(&self, row: usize, last: usize) -> Option<usize> {
        let next = self.last_row_of(self.visible_row(row)) + 1;
        (next <= last).then_some(next)
    }

    pub fn previous_visible(&self, row: usize) -> Option<usize> {
        let row = self.visible_row(row);
        row.checked_sub(1)
            .map(|previous| self.visible_row(previous))
    }

    pub fn step(&self, row: usize, count: usize, down: bool, last: usize) -> usize {
        let mut row = self.visible_row(row);
        for _ in 0..count {
            let next = if down {
                self.next_visible(row, last)
            } else {
                self.previous_visible(row)
            };
            match next {
                Some(next) => row = next,
                None => break,
            }
        }
        row
    }

    pub fn open_containing(&mut self, row: usize) {
        let before = self.closed.len();
        let ranges = &self.ranges;
        self.closed.retain(|start| {
            ranges
                .binary_search_by_key(start, |range| range.start)
                .ok()
                .is_none_or(|index| !(ranges[index].start < row && row <= ranges[index].end))
        });
        if self.closed.len() != before {
            self.rebuild_hidden();
        }
    }

    pub fn apply(&mut self, command: FoldCommand, row: usize) -> Result<(), &'static str> {
        let row = self.visible_row(row);
        match command {
            FoldCommand::OpenAll => self.closed.clear(),
            FoldCommand::CloseAll => {
                self.closed = self.ranges.iter().map(|range| range.start).collect();
            }
            FoldCommand::Open => {
                let range = self.closed_at(row).ok_or("no closed fold here")?;
                self.closed.remove(&range.start);
            }
            FoldCommand::Close => {
                let range = self.closable(row).ok_or("no fold here")?;
                self.closed.insert(range.start);
            }
            FoldCommand::Toggle => match self.closed_at(row) {
                Some(range) => {
                    self.closed.remove(&range.start);
                }
                None => {
                    let range = self.closable(row).ok_or("no fold here")?;
                    self.closed.insert(range.start);
                }
            },
        }
        self.rebuild_hidden();
        Ok(())
    }

    fn closable(&self, row: usize) -> Option<Range> {
        if let Some(range) = self
            .range_at(row)
            .filter(|range| !self.closed.contains(&range.start))
        {
            return Some(range);
        }
        self.ranges
            .iter()
            .filter(|range| range.contains(row) && !self.closed.contains(&range.start))
            .max_by_key(|range| range.start)
            .copied()
            .or_else(|| self.innermost(row))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = "{\n  \"user\": {\n    \"id\": 1,\n    \"tags\": [\n      \"a\"\n    ]\n  },\n  \"ok\": true\n}";

    fn folds(text: &str) -> (Buffer, Folds) {
        let buffer = Buffer::from_text(text);
        let mut folds = Folds::default();
        folds.refresh(&buffer);
        (buffer, folds)
    }

    #[test]
    fn finds_json_objects_and_arrays_with_their_closing_line() {
        let (_, folds) = folds(JSON);
        let found: Vec<(usize, usize)> = folds.ranges.iter().map(|r| (r.start, r.end)).collect();
        assert_eq!(found, vec![(0, 8), (1, 6), (3, 5)]);
    }

    #[test]
    fn finds_yaml_blocks_by_indentation() {
        let (_, folds) = folds("name: a\nheaders:\n  X: 1\n  Y: 2\nbody:\n  json:\n    a: 1\n");
        let found: Vec<(usize, usize)> = folds.ranges.iter().map(|r| (r.start, r.end)).collect();
        assert_eq!(found, vec![(1, 3), (4, 6), (5, 6)]);
    }

    #[test]
    fn closing_hides_rows_and_steps_skip_them() {
        let (buffer, mut folds) = folds(JSON);
        folds.apply(FoldCommand::Close, 1).unwrap();
        assert_eq!(folds.closed_at(1), Some(Range { start: 1, end: 6 }));
        assert_eq!(folds.visible_row(4), 1);
        assert_eq!(folds.step(0, 2, true, buffer.last_row()), 7);
        assert_eq!(folds.step(7, 1, false, buffer.last_row()), 1);
        folds.apply(FoldCommand::Toggle, 1).unwrap();
        assert!(!folds.has_closed());
    }

    #[test]
    fn za_inside_a_block_closes_the_innermost_one() {
        let (_, mut folds) = folds(JSON);
        folds.apply(FoldCommand::Toggle, 4).unwrap();
        assert_eq!(folds.visible_row(4), 3);
        folds.apply(FoldCommand::CloseAll, 0).unwrap();
        assert_eq!(folds.closed_at(0), Some(Range { start: 0, end: 8 }));
        assert_eq!(folds.visible_row(7), 0);
        folds.open_containing(4);
        assert!(!folds.has_closed());
    }
}
