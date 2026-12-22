use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::buffer::{Buffer, Pos};
use super::command::{
    ctrl, parse, plain_char, Action, Command, InsertAt, Operator, Parsed, Scroll, Target,
};
use super::motion::{self, FindSpec, Motion, MotionKind};
use super::object;
use super::register::{split_register, Host};
use super::{Editor, EditorMode, Event, Selection};
use crate::tui::input::is_window_key;

pub const INDENT: &str = "  ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub start: Pos,
    pub end: Pos,
    pub linewise: bool,
}

impl Region {
    fn rows(&self) -> (usize, usize) {
        let last = if !self.linewise && self.end.col == 0 && self.end.row > self.start.row {
            self.end.row - 1
        } else {
            self.end.row
        };
        (self.start.row, last)
    }

    fn selection(&self, buffer: &Buffer) -> Option<Selection> {
        if !self.linewise && self.start >= self.end {
            return None;
        }
        let end = if self.linewise || self.end.col > 0 {
            Pos::new(self.end.row, self.end.col.saturating_sub(1))
        } else {
            let row = self.end.row - 1;
            Pos::new(row, buffer.line_len(row))
        };
        Some(Selection {
            start: self.start,
            end,
            linewise: self.linewise,
        })
    }
}

const BLOCK_MARKERS: [&str; 6] = ["|", "|-", "|+", ">", ">-", ">+"];

pub fn next_indent(line: &str) -> String {
    let indent: String = line.chars().take_while(|c| *c == ' ').collect();
    let trimmed = line.trim_end();
    let opens = trimmed.ends_with([':', '{', '[', '('])
        || BLOCK_MARKERS.iter().any(|marker| {
            trimmed.ends_with(&format!(": {marker}")) || trimmed.trim_start() == *marker
        });
    if !opens {
        return indent;
    }
    let item = trimmed.trim_start().starts_with("- ") && trimmed.ends_with(':');
    format!("{indent}{INDENT}{}", if item { INDENT } else { "" })
}

fn toggle(c: char) -> String {
    if c.is_lowercase() {
        c.to_uppercase().collect()
    } else {
        c.to_lowercase().collect()
    }
}

fn transform(text: &str, operator: Operator) -> String {
    match operator {
        Operator::Lower => text.to_lowercase(),
        Operator::Upper => text.to_uppercase(),
        _ => text.chars().map(toggle).collect(),
    }
}

fn is_counted_window_key(keys: &[KeyEvent]) -> bool {
    keys.split_last().is_some_and(|(last, count)| {
        is_window_key(last)
            && count
                .iter()
                .all(|key| plain_char(key).is_some_and(|c| c.is_ascii_digit()))
    })
}

fn passes_through(key: &KeyEvent) -> bool {
    match key.code {
        KeyCode::Enter | KeyCode::Esc => true,
        KeyCode::Char(c) if !ctrl(key) => matches!(c, 'H' | 'L' | '[' | ']' | 'r' | 'q' | 'Z'),
        _ => false,
    }
}

fn changes_text(action: Action) -> bool {
    match action {
        Action::Operate(operator, _) | Action::OperateToJump(operator) => {
            operator != Operator::Yank
        }
        Action::Insert(_)
        | Action::Paste { .. }
        | Action::Replace(_)
        | Action::ToggleCaseChar
        | Action::Join
        | Action::Undo
        | Action::Redo
        | Action::Repeat
        | Action::SaveAndClose
        | Action::RecordMacro(_)
        | Action::PlayMacro(_)
        | Action::CloseWithoutSaving => true,
        _ => false,
    }
}

impl Editor {
    pub(super) fn normal_key(&mut self, key: KeyEvent, host: &mut dyn Host) -> Event {
        if self.read_only && self.pending.is_empty() && passes_through(&key) {
            return Event::Unhandled(vec![key]);
        }
        if key.code == KeyCode::Esc
            || (ctrl(&key) && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('[')))
        {
            self.pending.clear();
            return Event::None;
        }
        if self.pending.is_empty()
            && self.playing == 0
            && self.macro_recording.is_some()
            && plain_char(&key) == Some('q')
        {
            return self.stop_recording(host);
        }
        self.pending.push(key);
        let parsed = match split_register(&self.pending) {
            Parsed::Done((register, keys)) => {
                self.chosen_register = register;
                parse(&keys)
            }
            Parsed::Pending => Parsed::Pending,
            Parsed::Invalid => Parsed::Invalid,
        };
        match parsed {
            Parsed::Pending => Event::None,
            Parsed::Invalid => {
                let keys = std::mem::take(&mut self.pending);
                if self.read_only || is_counted_window_key(&keys) {
                    Event::Unhandled(keys)
                } else {
                    Event::None
                }
            }
            Parsed::Done(command) => {
                let keys = std::mem::take(&mut self.pending);
                if self.read_only && changes_text(command.action) {
                    return Event::Unhandled(keys);
                }
                self.execute(command, host)
            }
        }
    }

    fn execute(&mut self, command: Command, host: &mut dyn Host) -> Event {
        let Command {
            count,
            explicit_count,
            action,
        } = command;
        match action {
            Action::Move(motion) => return self.move_cursor(motion, count, explicit_count),
            Action::Operate(operator, target) => {
                if let Some(region) = self.region(operator, target, count, explicit_count) {
                    self.apply(operator, region, host);
                }
            }
            Action::Insert(at) => self.start_insert(at),
            Action::Paste { before } => self.paste(before, count, host),
            Action::Replace(ch) => self.replace_chars(ch, count),
            Action::ToggleCaseChar => self.toggle_case_chars(count),
            Action::Join => self.join(
                self.cursor.row,
                (self.cursor.row + count.max(2) - 1).min(self.buffer.last_row()),
            ),
            Action::Undo => return self.undo(count),
            Action::Redo => return self.redo(count),
            Action::Repeat => self.repeat(count, host),
            Action::Visual { line } => {
                self.anchor = self.cursor;
                self.mode = EditorMode::Visual { line };
            }
            Action::Search { forward } => {
                self.forget_recorded(1);
                return Event::Search { forward };
            }
            Action::SetMark(name) => self.marks.set(name, self.cursor),
            Action::RecordMacro(name) => self.start_recording(name),
            Action::PlayMacro(name) => return self.play_macro(name, count, host),
            Action::Scroll(scroll) => self.scroll(scroll, count),
            Action::CommandLine => {
                self.forget_recorded(1);
                return Event::CommandLine;
            }
            Action::SaveAndClose => return Event::SaveAndClose,
            Action::CloseWithoutSaving => return Event::Close { force: true },
            Action::Leader => return Event::Leader,
            Action::Fold(fold) => {
                if let Err(message) = self.folds.apply(fold, self.cursor.row) {
                    return Event::Message(message.to_string());
                }
            }
            Action::Jump => self.start_jump(None),
            Action::OperateToJump(operator) => self.start_jump(Some(operator)),
            Action::Hover => {
                if let Some(name) = self.hover_variable() {
                    return Event::Variable(name);
                }
                return match self.hover_text() {
                    Some(text) => Event::Hover(text),
                    None => Event::Message("nothing under the cursor".into()),
                };
            }
        }
        Event::None
    }

    pub(super) fn move_cursor(&mut self, motion: Motion, count: usize, explicit: bool) -> Event {
        let motion = match motion {
            Motion::SearchWord { forward } => match motion::word_under(&self.buffer, self.cursor) {
                Some(word) => {
                    self.last_search = Some((word, forward));
                    Motion::SearchNext { reverse: false }
                }
                None => return Event::Message("no word under the cursor".into()),
            },
            other => other,
        };
        if let Motion::Find {
            target,
            forward,
            till,
        } = motion
        {
            self.last_find = Some(FindSpec {
                target,
                forward,
                till,
            });
        }
        let Some(target) = motion::target(&self.context(count, explicit), motion) else {
            self.failed = true;
            return match motion {
                Motion::Mark { name, .. } => Event::Message(format!("mark {name} is not set")),
                Motion::SearchNext { .. } => match &self.last_search {
                    Some((query, _)) => Event::Message(format!("pattern not found: {query}")),
                    None => Event::Message("no previous search".into()),
                },
                _ => Event::None,
            };
        };
        self.failed |=
            motion.is_step() && target.row == self.cursor.row && target.col == self.cursor.col
                || motion.is_vertical() && target.row == self.cursor.row;
        self.jumped |= motion.is_jump();
        let allow_end = self.mode != EditorMode::Normal;
        self.cursor = self.buffer.clamp(target, allow_end);
        if matches!(motion, Motion::SearchNext { .. } | Motion::Mark { .. }) {
            self.folds.open_containing(self.cursor.row);
        }
        if motion.is_vertical() {
            return Event::None;
        }
        self.want_col = if matches!(motion, Motion::LineEnd) {
            usize::MAX
        } else {
            self.cursor.col
        };
        Event::None
    }

    fn region(
        &mut self,
        operator: Operator,
        target: Target,
        count: usize,
        explicit: bool,
    ) -> Option<Region> {
        let cursor = self.cursor;
        match target {
            Target::Lines => {
                let last = (cursor.row + count - 1).min(self.buffer.last_row());
                Some(Region {
                    start: Pos::new(cursor.row, 0),
                    end: Pos::new(last, 0),
                    linewise: true,
                })
            }
            Target::Chars { before } => {
                let len = self.buffer.line_len(cursor.row);
                if before {
                    (cursor.col > 0).then(|| Region {
                        start: Pos::new(cursor.row, cursor.col.saturating_sub(count)),
                        end: cursor,
                        linewise: false,
                    })
                } else {
                    (len > 0).then(|| Region {
                        start: cursor,
                        end: Pos::new(cursor.row, (cursor.col + count).min(len)),
                        linewise: false,
                    })
                }
            }
            Target::Object(object) => {
                let (start, end) = object::select(&self.buffer, cursor, object)?;
                Some(Region {
                    start,
                    end,
                    linewise: false,
                })
            }
            Target::Motion(motion) => {
                let on_word = self
                    .buffer
                    .char_at(cursor)
                    .is_some_and(|c| !c.is_whitespace());
                if operator == Operator::Change
                    && on_word
                    && count == 1
                    && matches!(motion, Motion::WordForward { .. })
                {
                    let big = matches!(motion, Motion::WordForward { big: true });
                    let next = self.buffer.char_at(Pos::new(cursor.row, cursor.col + 1));
                    let current = self.buffer.char_at(cursor);
                    if next.is_none_or(|n| {
                        motion::same_class(current.unwrap_or(' '), n, big) == Some(false)
                    }) {
                        return Some(Region {
                            start: cursor,
                            end: Pos::new(cursor.row, cursor.col + 1),
                            linewise: false,
                        });
                    }
                }
                let motion = match motion {
                    Motion::WordForward { big } if operator == Operator::Change && on_word => {
                        Motion::WordEnd { big }
                    }
                    Motion::SearchWord { .. } => return None,
                    other => other,
                };
                if let Motion::Find {
                    target,
                    forward,
                    till,
                } = motion
                {
                    self.last_find = Some(FindSpec {
                        target,
                        forward,
                        till,
                    });
                }
                let target = motion::target(&self.context(count, explicit), motion)?;
                let (start, end) = if target < cursor {
                    (target, cursor)
                } else {
                    (cursor, target)
                };
                match motion.kind() {
                    MotionKind::Linewise => Some(Region {
                        start: Pos::new(start.row, 0),
                        end: Pos::new(end.row, 0),
                        linewise: true,
                    }),
                    MotionKind::Inclusive => {
                        let end = if self.buffer.line_len(end.row) == 0 {
                            end
                        } else {
                            Pos::new(end.row, end.col + 1)
                        };
                        Some(Region {
                            start,
                            end,
                            linewise: false,
                        })
                    }
                    MotionKind::Exclusive => {
                        if let Motion::WordForward { .. } = motion {
                            if end.row > start.row {
                                let row = end.row - 1;
                                return Some(Region {
                                    start,
                                    end: Pos::new(row, self.buffer.line_len(row)),
                                    linewise: false,
                                });
                            }
                            return Some(Region {
                                start,
                                end,
                                linewise: false,
                            });
                        }
                        if end.col == 0 && end.row > start.row {
                            let row = end.row - 1;
                            if start.col <= self.buffer.first_non_blank(start.row) {
                                return Some(Region {
                                    start: Pos::new(start.row, 0),
                                    end: Pos::new(row, 0),
                                    linewise: true,
                                });
                            }
                            return Some(Region {
                                start,
                                end: Pos::new(row, self.buffer.line_len(row)),
                                linewise: false,
                            });
                        }
                        (start != end).then_some(Region {
                            start,
                            end,
                            linewise: false,
                        })
                    }
                }
            }
        }
    }

    pub(super) fn apply(&mut self, operator: Operator, region: Region, host: &mut dyn Host) {
        let region = self.through_folds(region);
        let (first, last) = region.rows();
        match operator {
            Operator::Yank => {
                if let Some(selection) = region.selection(&self.buffer) {
                    self.flash_yank(selection);
                }
                let text = if region.linewise {
                    self.buffer.line_block(first, last)
                } else {
                    self.buffer.slice(region.start, region.end)
                };
                self.store(text, region.linewise, true, host);
                if !region.linewise || region.start.row < self.cursor.row {
                    let col = if region.linewise {
                        self.cursor.col
                    } else {
                        region.start.col
                    };
                    self.set_cursor(Pos::new(region.start.row, col));
                }
            }
            Operator::Delete => {
                if region.linewise {
                    let text = self.buffer.delete_lines(first, last);
                    self.store(text, true, false, host);
                    let row = first.min(self.buffer.last_row());
                    self.set_cursor(Pos::new(row, self.buffer.first_non_blank(row)));
                } else {
                    let text = self.buffer.delete(region.start, region.end);
                    self.store(text, false, false, host);
                    self.set_cursor(region.start);
                }
            }
            Operator::Change => {
                self.mode = EditorMode::Insert;
                if region.linewise {
                    let indent = self.buffer.indent(first);
                    let text = self.buffer.delete_lines(first, last);
                    self.store(text, true, false, host);
                    if self.buffer.len() == 1 && self.buffer.line(0).is_empty() && first == 0 {
                        self.buffer.replace_line(0, indent.clone());
                    } else {
                        self.buffer.insert_lines(first, &format!("{indent}\n"));
                    }
                    self.cursor = Pos::new(first, indent.chars().count());
                    self.auto_indent_row = (!indent.is_empty()).then_some(first);
                } else {
                    let text = self.buffer.delete(region.start, region.end);
                    self.store(text, false, false, host);
                    self.cursor = region.start;
                }
                self.want_col = self.cursor.col;
            }
            Operator::Indent | Operator::Outdent => {
                for row in first..=last {
                    let line = self.buffer.line(row).to_string();
                    let changed = if operator == Operator::Indent {
                        if line.is_empty() {
                            line
                        } else {
                            format!("{INDENT}{line}")
                        }
                    } else {
                        let spaces = line
                            .chars()
                            .take(INDENT.len())
                            .take_while(|c| *c == ' ')
                            .count();
                        line[spaces..].to_string()
                    };
                    self.buffer.replace_line(row, changed);
                }
                self.set_cursor(Pos::new(first, self.buffer.first_non_blank(first)));
            }
            Operator::Lower | Operator::Upper | Operator::ToggleCase => {
                let (start, end) = if region.linewise {
                    (
                        Pos::new(first, 0),
                        Pos::new(last, self.buffer.line_len(last)),
                    )
                } else {
                    (region.start, region.end)
                };
                let text = transform(&self.buffer.slice(start, end), operator);
                self.buffer.delete(start, end);
                self.buffer.insert(start, &text);
                self.set_cursor(start);
            }
        }
    }

    fn through_folds(&self, region: Region) -> Region {
        if !region.linewise || !self.folds.has_closed() {
            return region;
        }
        let start = self.folds.visible_row(region.start.row);
        let end = self
            .folds
            .last_row_of(self.folds.visible_row(region.end.row));
        Region {
            start: Pos::new(start, 0),
            end: Pos::new(end, 0),
            linewise: true,
        }
    }

    fn start_insert(&mut self, at: InsertAt) {
        let row = self.cursor.row;
        self.mode = EditorMode::Insert;
        match at {
            InsertAt::Before => {}
            InsertAt::After => {
                self.cursor.col = (self.cursor.col + 1).min(self.buffer.line_len(row))
            }
            InsertAt::LineStart => self.cursor.col = self.buffer.first_non_blank(row),
            InsertAt::LineEnd => self.cursor.col = self.buffer.line_len(row),
            InsertAt::Below | InsertAt::Above => {
                let indent = self.indent_for_new_line(row, at == InsertAt::Below);
                let target = if at == InsertAt::Below { row + 1 } else { row };
                self.buffer.insert_lines(target, &format!("{indent}\n"));
                self.cursor = Pos::new(target, indent.chars().count());
                self.auto_indent_row = (!indent.is_empty()).then_some(target);
            }
        }
        self.want_col = self.cursor.col;
    }

    fn indent_for_new_line(&self, row: usize, below: bool) -> String {
        if below {
            next_indent(self.buffer.line(row))
        } else {
            self.buffer.indent(row)
        }
    }

    fn paste(&mut self, before: bool, count: usize, host: &mut dyn Host) {
        let register = self.fetch(host);
        if register.text.is_empty() {
            return;
        }
        if register.linewise {
            let row = if before {
                self.cursor.row
            } else {
                self.cursor.row + 1
            };
            self.buffer.insert_lines(row, &register.text.repeat(count));
            self.set_cursor(Pos::new(row, self.buffer.first_non_blank(row)));
        } else {
            let at = if before || self.buffer.line_len(self.cursor.row) == 0 {
                self.cursor
            } else {
                Pos::new(self.cursor.row, self.cursor.col + 1)
            };
            let end = self.buffer.insert(at, &register.text.repeat(count));
            let last = if end.col == 0 {
                end
            } else {
                Pos::new(end.row, end.col - 1)
            };
            self.set_cursor(if register.text.contains('\n') {
                at
            } else {
                last
            });
        }
    }

    fn replace_chars(&mut self, ch: char, count: usize) {
        let Pos { row, col } = self.cursor;
        if col + count > self.buffer.line_len(row) {
            return;
        }
        let end = Pos::new(row, col + count);
        self.buffer.delete(self.cursor, end);
        if ch == '\n' {
            self.buffer.insert(self.cursor, "\n");
            let indent = self.buffer.indent(row);
            let next = Pos::new(row + 1, 0);
            self.buffer.insert(next, &indent);
            self.set_cursor(Pos::new(row + 1, indent.chars().count()));
            return;
        }
        self.buffer
            .insert(self.cursor, &ch.to_string().repeat(count));
        self.set_cursor(Pos::new(row, col + count - 1));
    }

    fn toggle_case_chars(&mut self, count: usize) {
        let Pos { row, col } = self.cursor;
        let len = self.buffer.line_len(row);
        if len == 0 {
            return;
        }
        let end = Pos::new(row, (col + count).min(len));
        let text = transform(&self.buffer.slice(self.cursor, end), Operator::ToggleCase);
        self.buffer.delete(self.cursor, end);
        self.buffer.insert(self.cursor, &text);
        self.set_cursor(Pos::new(row, end.col.min(len - 1)));
    }

    pub(super) fn join(&mut self, first: usize, last: usize) {
        if first >= last {
            return;
        }
        let mut col = 0;
        for _ in first..last {
            let current = self.buffer.line(first).trim_end().to_string();
            let next = self.buffer.line(first + 1).trim_start().to_string();
            let separator = if current.is_empty() || next.is_empty() || next.starts_with(')') {
                ""
            } else {
                " "
            };
            col = current.chars().count();
            self.buffer
                .replace_line(first, format!("{current}{separator}{next}"));
            self.buffer.delete_lines(first + 1, first + 1);
        }
        self.set_cursor(Pos::new(first, col));
    }

    fn undo(&mut self, count: usize) -> Event {
        self.history_handled = true;
        for step in 0..count {
            match self.history.undo(self.snapshot()) {
                Some(snapshot) => self.restore(snapshot),
                None if step == 0 => return Event::Message("already at oldest change".into()),
                None => break,
            }
        }
        Event::None
    }

    fn redo(&mut self, count: usize) -> Event {
        self.history_handled = true;
        for step in 0..count {
            match self.history.redo(self.snapshot()) {
                Some(snapshot) => self.restore(snapshot),
                None if step == 0 => return Event::Message("already at newest change".into()),
                None => break,
            }
        }
        Event::None
    }

    fn repeat(&mut self, count: usize, host: &mut dyn Host) {
        let keys = self.last_change.clone();
        if keys.is_empty() {
            return;
        }
        self.change_start = None;
        self.replaying = true;
        for _ in 0..count {
            for key in &keys {
                self.handle(*key, host);
            }
        }
        self.replaying = false;
        self.history_handled = true;
    }

    pub(super) fn scroll(&mut self, scroll: Scroll, count: usize) {
        let height = self.view.height().max(1);
        let top = self.view.top();
        let last = self.buffer.last_row();
        let max_top = last.saturating_sub(height.saturating_sub(1));
        let row = self.cursor.row;
        let (new_top, new_row) = match scroll {
            Scroll::LineDown => ((top + count).min(last), row.max((top + count).min(last))),
            Scroll::LineUp => (
                top.saturating_sub(count),
                row.min(top.saturating_sub(count) + height - 1),
            ),
            Scroll::HalfDown | Scroll::PageDown => {
                let amount = if scroll == Scroll::HalfDown {
                    (height / 2).max(1)
                } else {
                    height.saturating_sub(2).max(1)
                } * count;
                ((top + amount).min(max_top), (row + amount).min(last))
            }
            Scroll::HalfUp | Scroll::PageUp => {
                let amount = if scroll == Scroll::HalfUp {
                    (height / 2).max(1)
                } else {
                    height.saturating_sub(2).max(1)
                } * count;
                (top.saturating_sub(amount), row.saturating_sub(amount))
            }
            Scroll::CursorTop => (row, row),
            Scroll::CursorCenter => (row.saturating_sub(height / 2), row),
            Scroll::CursorBottom => (row.saturating_sub(height - 1), row),
        };
        self.view.set_top(new_top, &self.buffer);
        let margin = 4.min(height.saturating_sub(1) / 2);
        let top = self.view.top();
        let low = if top == 0 { 0 } else { top + margin };
        let high = if top + height > last {
            last
        } else {
            (top + height - 1).saturating_sub(margin)
        };
        let new_row = new_row.clamp(low.min(high), high).min(last);
        if new_row != row {
            let col = self.want_col;
            self.cursor = self.buffer.clamp(Pos::new(new_row, col), false);
        }
    }
}
