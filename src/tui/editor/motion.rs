use unicode_width::UnicodeWidthChar;

use super::buffer::{Buffer, Pos};
use super::fold::Folds;
use super::marks::Marks;
use super::view::{breaks, column_of};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    DisplayUp,
    DisplayDown,
    NextLineStart,
    PreviousLineStart,
    WordForward {
        big: bool,
    },
    WordBackward {
        big: bool,
    },
    WordEnd {
        big: bool,
    },
    WordEndBackward {
        big: bool,
    },
    LineStart,
    FirstNonBlank,
    LineEnd,
    LastNonBlank,
    FileStart,
    FileEnd,
    Find {
        target: char,
        forward: bool,
        till: bool,
    },
    RepeatFind {
        reverse: bool,
    },
    MatchPair,
    ParagraphForward,
    ParagraphBackward,
    ScreenTop,
    ScreenMiddle,
    ScreenBottom,
    SearchNext {
        reverse: bool,
    },
    SearchWord {
        forward: bool,
    },
    Mark {
        name: char,
        line: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionKind {
    Exclusive,
    Inclusive,
    Linewise,
}

impl Motion {
    pub fn kind(self) -> MotionKind {
        match self {
            Motion::Up
            | Motion::Down
            | Motion::NextLineStart
            | Motion::PreviousLineStart
            | Motion::FileStart
            | Motion::FileEnd
            | Motion::ScreenTop
            | Motion::ScreenMiddle
            | Motion::ScreenBottom
            | Motion::Mark { line: true, .. } => MotionKind::Linewise,
            Motion::WordEnd { .. }
            | Motion::WordEndBackward { .. }
            | Motion::LineEnd
            | Motion::LastNonBlank
            | Motion::MatchPair
            | Motion::Find { .. }
            | Motion::RepeatFind { .. } => MotionKind::Inclusive,
            _ => MotionKind::Exclusive,
        }
    }

    pub fn is_jump(self) -> bool {
        matches!(
            self,
            Motion::FileStart
                | Motion::FileEnd
                | Motion::MatchPair
                | Motion::ParagraphForward
                | Motion::ParagraphBackward
                | Motion::ScreenTop
                | Motion::ScreenMiddle
                | Motion::ScreenBottom
                | Motion::SearchNext { .. }
                | Motion::Mark { .. }
        )
    }

    pub fn is_step(self) -> bool {
        matches!(
            self,
            Motion::Left
                | Motion::Right
                | Motion::WordForward { .. }
                | Motion::WordBackward { .. }
                | Motion::NextLineStart
                | Motion::PreviousLineStart
        )
    }

    pub fn is_vertical(self) -> bool {
        matches!(self, Motion::Up | Motion::Down)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindSpec {
    pub target: char,
    pub forward: bool,
    pub till: bool,
}

pub struct Context<'a> {
    pub buffer: &'a Buffer,
    pub cursor: Pos,
    pub want_col: usize,
    pub count: usize,
    pub explicit_count: bool,
    pub last_find: Option<FindSpec>,
    pub search: Option<(&'a str, bool)>,
    pub view_top: usize,
    pub view_height: usize,
    pub folds: &'a Folds,
    pub wrap: Option<usize>,
    pub marks: &'a Marks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Blank,
    Word,
    Punct,
}

fn class(ch: char, big: bool) -> Class {
    if ch.is_whitespace() {
        Class::Blank
    } else if big || ch.is_alphanumeric() || ch == '_' {
        Class::Word
    } else {
        Class::Punct
    }
}

pub fn same_class(a: char, b: char, big: bool) -> Option<bool> {
    let (a, b) = (class(a, big), class(b, big));
    (a != Class::Blank).then_some(a == b)
}

struct Walker<'a> {
    buffer: &'a Buffer,
    pos: Pos,
}

impl Walker<'_> {
    fn ch(&self) -> char {
        self.buffer.char_at(self.pos).unwrap_or('\n')
    }

    fn on_empty_line(&self) -> bool {
        self.buffer.line_len(self.pos.row) == 0
    }

    fn forward(&mut self) -> bool {
        if self.pos.col < self.buffer.line_len(self.pos.row) {
            self.pos.col += 1;
            true
        } else if self.pos.row < self.buffer.last_row() {
            self.pos = Pos::new(self.pos.row + 1, 0);
            true
        } else {
            false
        }
    }

    fn backward(&mut self) -> bool {
        if self.pos.col > 0 {
            self.pos.col -= 1;
            true
        } else if self.pos.row > 0 {
            self.pos.row -= 1;
            self.pos.col = self.buffer.line_len(self.pos.row);
            true
        } else {
            false
        }
    }

    fn class(&self, big: bool) -> Class {
        class(self.ch(), big)
    }
}

fn word_forward(buffer: &Buffer, pos: Pos, big: bool) -> Pos {
    let mut walker = Walker { buffer, pos };
    let start = walker.class(big);
    if start != Class::Blank {
        while walker.class(big) == start {
            if !walker.forward() {
                return buffer.end_of_buffer();
            }
        }
    }
    while walker.class(big) == Class::Blank {
        let row = walker.pos.row;
        if !walker.forward() {
            return buffer.end_of_buffer();
        }
        if walker.pos.row != row && walker.on_empty_line() {
            break;
        }
    }
    walker.pos
}

fn word_end(buffer: &Buffer, pos: Pos, big: bool) -> Pos {
    let mut walker = Walker { buffer, pos };
    if !walker.forward() {
        return pos;
    }
    while walker.class(big) == Class::Blank {
        if !walker.forward() {
            return walker.pos;
        }
    }
    let class = walker.class(big);
    loop {
        let before = walker.pos;
        if !walker.forward() || walker.class(big) != class {
            return before;
        }
    }
}

fn word_backward(buffer: &Buffer, pos: Pos, big: bool) -> Pos {
    let mut walker = Walker { buffer, pos };
    if !walker.backward() {
        return pos;
    }
    while walker.class(big) == Class::Blank {
        if walker.on_empty_line() && walker.pos != pos {
            return walker.pos;
        }
        if !walker.backward() {
            return walker.pos;
        }
    }
    let class = walker.class(big);
    loop {
        let before = walker.pos;
        if !walker.backward() || walker.class(big) != class {
            return before;
        }
    }
}

fn word_end_backward(buffer: &Buffer, pos: Pos, big: bool) -> Pos {
    let mut walker = Walker { buffer, pos };
    let start = walker.class(big);
    if start != Class::Blank {
        while walker.class(big) == start {
            if !walker.backward() {
                return Pos::default();
            }
        }
    }
    while walker.class(big) == Class::Blank {
        if walker.on_empty_line() {
            return walker.pos;
        }
        if !walker.backward() {
            return Pos::default();
        }
    }
    walker.pos
}

pub fn find_in_line(buffer: &Buffer, pos: Pos, spec: FindSpec, count: usize) -> Option<Pos> {
    let chars: Vec<char> = buffer.line(pos.row).chars().collect();
    let mut col = pos.col;
    for step in 0..count {
        let skip_adjacent = spec.till && step == 0;
        col = if spec.forward {
            let from =
                col + 1 + usize::from(skip_adjacent && chars.get(col + 1) == Some(&spec.target));
            (from..chars.len()).find(|&i| chars[i] == spec.target)?
        } else {
            let to = col.saturating_sub(usize::from(
                skip_adjacent && col >= 1 && chars.get(col - 1) == Some(&spec.target),
            ));
            (0..to).rev().find(|&i| chars[i] == spec.target)?
        };
    }
    let col = match (spec.till, spec.forward) {
        (true, true) => col - 1,
        (true, false) => col + 1,
        _ => col,
    };
    Some(Pos::new(pos.row, col))
}

const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];

pub fn match_pair(buffer: &Buffer, pos: Pos) -> Option<Pos> {
    let line: Vec<char> = buffer.line(pos.row).chars().collect();
    let start = (pos.col..line.len())
        .find(|&i| PAIRS.iter().any(|(o, c)| line[i] == *o || line[i] == *c))?;
    let ch = line[start];
    let (open, close, forward) = PAIRS.iter().find_map(|&(o, c)| {
        (ch == o)
            .then_some((o, c, true))
            .or((ch == c).then_some((o, c, false)))
    })?;
    let mut walker = Walker {
        buffer,
        pos: Pos::new(pos.row, start),
    };
    let mut depth = 0usize;
    loop {
        let current = walker.ch();
        if current == open {
            depth = if forward {
                depth + 1
            } else {
                depth.checked_sub(1)?
            };
        } else if current == close {
            depth = if forward {
                depth.checked_sub(1)?
            } else {
                depth + 1
            };
        }
        if depth == 0 {
            return Some(walker.pos);
        }
        let moved = if forward {
            walker.forward()
        } else {
            walker.backward()
        };
        if !moved {
            return None;
        }
    }
}

fn is_blank_line(buffer: &Buffer, row: usize) -> bool {
    buffer.line(row).trim().is_empty()
}

fn paragraph(buffer: &Buffer, row: usize, forward: bool) -> Pos {
    let mut row = row;
    if forward {
        while row < buffer.last_row() && is_blank_line(buffer, row) {
            row += 1;
        }
        while row < buffer.last_row() && !is_blank_line(buffer, row) {
            row += 1;
        }
        if row == buffer.last_row() && !is_blank_line(buffer, row) {
            return buffer.end_of_buffer();
        }
    } else {
        while row > 0 && is_blank_line(buffer, row) {
            row -= 1;
        }
        while row > 0 && !is_blank_line(buffer, row) {
            row -= 1;
        }
    }
    Pos::new(row, 0)
}

pub fn occurrences(line: &str, query: &str) -> Vec<usize> {
    let fold = !query.chars().any(char::is_uppercase);
    let normalize = |c: char| {
        if fold {
            c.to_lowercase().next().unwrap_or(c)
        } else {
            c
        }
    };
    let needle: Vec<char> = query.chars().map(normalize).collect();
    let line: Vec<char> = line.chars().map(normalize).collect();
    if needle.is_empty() || line.len() < needle.len() {
        return Vec::new();
    }
    (0..=line.len() - needle.len())
        .filter(|&i| line[i..i + needle.len()] == needle[..])
        .collect()
}

pub fn search(buffer: &Buffer, from: Pos, query: &str, forward: bool) -> Option<Pos> {
    let rows = buffer.len();
    for offset in 0..=rows {
        let row = if forward {
            (from.row + offset) % rows
        } else {
            (from.row + rows * 2 - offset) % rows
        };
        let cols = occurrences(buffer.line(row), query);
        let found = if forward {
            cols.into_iter().find(|&c| offset > 0 || c > from.col)
        } else {
            cols.into_iter().rev().find(|&c| offset > 0 || c < from.col)
        };
        if let Some(col) = found {
            return Some(Pos::new(row, col));
        }
    }
    None
}

pub fn word_under(buffer: &Buffer, pos: Pos) -> Option<String> {
    let chars: Vec<char> = buffer.line(pos.row).chars().collect();
    let start = (pos.col..chars.len()).find(|&i| class(chars[i], false) == Class::Word)?;
    let mut left = start;
    while left > 0 && class(chars[left - 1], false) == Class::Word {
        left -= 1;
    }
    let mut right = start;
    while right < chars.len() && class(chars[right], false) == Class::Word {
        right += 1;
    }
    Some(chars[left..right].iter().collect())
}

fn row_motion(buffer: &Buffer, row: usize) -> Pos {
    let row = row.min(buffer.last_row());
    Pos::new(row, buffer.first_non_blank(row))
}

fn col_at_width(line: &str, start: usize, end: usize, offset: usize) -> usize {
    let mut used = 0;
    for (index, ch) in line.chars().enumerate().skip(start) {
        if index >= end {
            return end.saturating_sub(1).max(start);
        }
        used += ch.width().unwrap_or(0);
        if used > offset {
            return index;
        }
    }
    end.saturating_sub(1).max(start)
}

fn display_step(context: &Context, width: usize, down: bool) -> Pos {
    let buffer = context.buffer;
    let folds = context.folds;
    let mut row = folds.visible_row(context.cursor.row);
    let starts = |row: usize| {
        if folds.closed_at(row).is_some() {
            vec![0]
        } else {
            breaks(buffer.line(row), width)
        }
    };
    let mut segments = starts(row);
    let mut segment = segments
        .partition_point(|start| *start <= context.cursor.col)
        .saturating_sub(1);
    let line = buffer.line(row);
    let offset = column_of(line, context.cursor.col) - column_of(line, segments[segment]);
    for _ in 0..context.count {
        if down {
            if segment + 1 < segments.len() {
                segment += 1;
            } else if let Some(next) = folds.next_visible(row, buffer.last_row()) {
                row = next;
                segments = starts(row);
                segment = 0;
            }
        } else if segment > 0 {
            segment -= 1;
        } else if let Some(previous) = folds.previous_visible(row) {
            row = previous;
            segments = starts(row);
            segment = segments.len() - 1;
        }
    }
    let end = segments
        .get(segment + 1)
        .copied()
        .unwrap_or_else(|| buffer.line_len(row));
    Pos::new(
        row,
        col_at_width(buffer.line(row), segments[segment], end, offset),
    )
}

pub fn target(context: &Context, motion: Motion) -> Option<Pos> {
    let Context {
        buffer,
        cursor,
        count,
        ..
    } = *context;
    let repeat = |step: &dyn Fn(Pos) -> Pos| (0..count).fold(cursor, |pos, _| step(pos));
    let pos = match motion {
        Motion::Mark { name, line } => {
            let pos = buffer.clamp(context.marks.get(name)?, false);
            if line {
                Pos::new(pos.row, buffer.first_non_blank(pos.row))
            } else {
                pos
            }
        }
        Motion::Left => Pos::new(cursor.row, cursor.col.saturating_sub(count)),
        Motion::Right => Pos::new(
            cursor.row,
            (cursor.col + count).min(buffer.line_len(cursor.row)),
        ),
        Motion::Up => Pos::new(
            context
                .folds
                .step(cursor.row, count, false, buffer.last_row()),
            context.want_col,
        ),
        Motion::Down => Pos::new(
            context
                .folds
                .step(cursor.row, count, true, buffer.last_row()),
            context.want_col,
        ),
        Motion::DisplayUp | Motion::DisplayDown => match context.wrap {
            Some(width) => display_step(context, width, motion == Motion::DisplayDown),
            None => Pos::new(
                context.folds.step(
                    cursor.row,
                    count,
                    motion == Motion::DisplayDown,
                    buffer.last_row(),
                ),
                context.want_col,
            ),
        },
        Motion::NextLineStart => row_motion(buffer, cursor.row + count),
        Motion::PreviousLineStart => row_motion(buffer, cursor.row.saturating_sub(count)),
        Motion::WordForward { big } => repeat(&|pos| word_forward(buffer, pos, big)),
        Motion::WordBackward { big } => repeat(&|pos| word_backward(buffer, pos, big)),
        Motion::WordEnd { big } => repeat(&|pos| word_end(buffer, pos, big)),
        Motion::WordEndBackward { big } => repeat(&|pos| word_end_backward(buffer, pos, big)),
        Motion::LineStart => Pos::new(cursor.row, 0),
        Motion::FirstNonBlank => Pos::new(cursor.row, buffer.first_non_blank(cursor.row)),
        Motion::LineEnd => {
            let row = (cursor.row + count - 1).min(buffer.last_row());
            Pos::new(row, buffer.line_len(row).saturating_sub(1))
        }
        Motion::LastNonBlank => {
            let row = (cursor.row + count - 1).min(buffer.last_row());
            let trimmed = buffer.line(row).trim_end().chars().count();
            Pos::new(row, trimmed.saturating_sub(1))
        }
        Motion::FileStart => row_motion(buffer, if context.explicit_count { count - 1 } else { 0 }),
        Motion::FileEnd => row_motion(
            buffer,
            if context.explicit_count {
                count - 1
            } else {
                buffer.last_row()
            },
        ),
        Motion::Find {
            target,
            forward,
            till,
        } => find_in_line(
            buffer,
            cursor,
            FindSpec {
                target,
                forward,
                till,
            },
            count,
        )?,
        Motion::RepeatFind { reverse } => {
            let mut spec = context.last_find?;
            if reverse {
                spec.forward = !spec.forward;
            }
            find_in_line(buffer, cursor, spec, count)?
        }
        Motion::MatchPair => match_pair(buffer, cursor)?,
        Motion::ParagraphForward => repeat(&|pos| paragraph(buffer, pos.row, true)),
        Motion::ParagraphBackward => repeat(&|pos| paragraph(buffer, pos.row, false)),
        Motion::ScreenTop => row_motion(buffer, context.view_top + count - 1),
        Motion::ScreenMiddle => {
            let visible = context
                .view_height
                .min(buffer.len().saturating_sub(context.view_top))
                .max(1);
            row_motion(buffer, context.view_top + (visible - 1) / 2)
        }
        Motion::ScreenBottom => {
            let bottom = (context.view_top + context.view_height.max(1) - 1).min(buffer.last_row());
            row_motion(buffer, bottom.saturating_sub(count - 1))
        }
        Motion::SearchNext { reverse } => {
            let (query, forward) = context.search?;
            let forward = forward != reverse;
            (0..count).try_fold(cursor, |pos, _| search(buffer, pos, query, forward))?
        }
        Motion::SearchWord { .. } => return None,
    };
    Some(pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, cursor: Pos, motion: Motion, count: usize) -> Pos {
        let buffer = Buffer::from_text(text);
        let context = Context {
            buffer: &buffer,
            cursor,
            want_col: cursor.col,
            count,
            explicit_count: false,
            last_find: None,
            search: None,
            view_top: 0,
            view_height: 20,
            folds: &Folds::default(),
            wrap: None,
            marks: &Marks::default(),
        };
        target(&context, motion).unwrap()
    }

    #[test]
    fn word_motions() {
        let text = "url: \"{{base}}/users\"\n\nnext line";
        assert_eq!(
            at(text, Pos::new(0, 0), Motion::WordForward { big: false }, 1),
            Pos::new(0, 3)
        );
        assert_eq!(
            at(text, Pos::new(0, 0), Motion::WordForward { big: true }, 1),
            Pos::new(0, 5)
        );
        assert_eq!(
            at(text, Pos::new(0, 5), Motion::WordForward { big: true }, 1),
            Pos::new(1, 0)
        );
        assert_eq!(
            at(text, Pos::new(1, 0), Motion::WordForward { big: false }, 1),
            Pos::new(2, 0)
        );
        assert_eq!(
            at(text, Pos::new(0, 0), Motion::WordEnd { big: false }, 1),
            Pos::new(0, 2)
        );
        assert_eq!(
            at(text, Pos::new(2, 0), Motion::WordBackward { big: false }, 1),
            Pos::new(1, 0)
        );
        assert_eq!(
            at(text, Pos::new(2, 5), Motion::WordBackward { big: false }, 2),
            Pos::new(1, 0)
        );
        assert_eq!(
            at(
                text,
                Pos::new(2, 5),
                Motion::WordEndBackward { big: false },
                1
            ),
            Pos::new(2, 3)
        );
    }

    #[test]
    fn find_and_pairs() {
        let text = "body: { a: [1, 2] }";
        let find = |target, forward, till, col| {
            at(
                text,
                Pos::new(0, col),
                Motion::Find {
                    target,
                    forward,
                    till,
                },
                1,
            )
        };
        assert_eq!(find('[', true, false, 0), Pos::new(0, 11));
        assert_eq!(find('[', true, true, 0), Pos::new(0, 10));
        assert_eq!(find(':', false, false, 12), Pos::new(0, 9));
        assert_eq!(
            at(text, Pos::new(0, 0), Motion::MatchPair, 1),
            Pos::new(0, 18)
        );
        assert_eq!(
            at(text, Pos::new(0, 18), Motion::MatchPair, 1),
            Pos::new(0, 6)
        );
    }

    #[test]
    fn search_wraps_and_uses_smartcase() {
        let buffer = Buffer::from_text("Token\nx\ntoken");
        assert_eq!(
            search(&buffer, Pos::new(0, 0), "token", true),
            Some(Pos::new(2, 0))
        );
        assert_eq!(
            search(&buffer, Pos::new(2, 0), "token", true),
            Some(Pos::new(0, 0))
        );
        assert_eq!(
            search(&buffer, Pos::new(0, 0), "Token", true),
            Some(Pos::new(0, 0))
        );
    }
}
