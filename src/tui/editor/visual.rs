use ratatui::crossterm::event::KeyEvent;

use super::buffer::Pos;
use super::command::{parse_visual, Operator, Parsed, VisualAction};
use super::normal::Region;
use super::object;
use super::register::{split_register, Host};
use super::{Editor, EditorMode, Event};

impl Editor {
    fn parse_selection(&mut self) -> Parsed<(usize, bool, VisualAction)> {
        match split_register(&self.pending) {
            Parsed::Done((register, keys)) => {
                self.chosen_register = register;
                parse_visual(&keys)
            }
            Parsed::Pending => Parsed::Pending,
            Parsed::Invalid => Parsed::Invalid,
        }
    }

    pub(super) fn visual_key(&mut self, key: KeyEvent, line: bool, host: &mut dyn Host) -> Event {
        self.pending.push(key);
        let (count, explicit, action) = match self.parse_selection() {
            Parsed::Pending => return Event::None,
            Parsed::Invalid => {
                self.pending.clear();
                return Event::None;
            }
            Parsed::Done(done) => {
                self.pending.clear();
                done
            }
        };
        if self.read_only
            && matches!(
                action,
                VisualAction::Operate(operator) if operator != Operator::Yank
            ) | matches!(
                action,
                VisualAction::Paste | VisualAction::Replace(_) | VisualAction::Join
            )
        {
            return Event::Message("read-only: only y copies here".into());
        }
        match action {
            VisualAction::Move(motion) => return self.move_cursor(motion, count, explicit),
            VisualAction::Select(object) => {
                if let Some((start, end)) = object::select(&self.buffer, self.cursor, object) {
                    self.anchor = start;
                    let end = if end.col == 0 && end.row > start.row {
                        Pos::new(end.row - 1, self.buffer.line_len(end.row - 1))
                    } else {
                        Pos::new(end.row, end.col.saturating_sub(1))
                    };
                    self.cursor = end;
                    self.want_col = end.col;
                }
            }
            VisualAction::Operate(operator) => {
                let region = self.visual_region(line);
                self.mode = EditorMode::Normal;
                self.apply(operator, region, host);
                if operator == Operator::Change {
                    self.mode = EditorMode::Insert;
                }
            }
            VisualAction::SwapEnds => std::mem::swap(&mut self.anchor, &mut self.cursor),
            VisualAction::Paste => {
                let register = self.fetch(host);
                let region = self.visual_region(line);
                self.mode = EditorMode::Normal;
                let removed = if region.linewise {
                    self.buffer.delete_lines(region.start.row, region.end.row)
                } else {
                    self.buffer.delete(region.start, region.end)
                };
                if register.linewise {
                    let row = if region.linewise {
                        region.start.row
                    } else {
                        region.start.row + 1
                    };
                    self.buffer.insert_lines(row, &register.text);
                    self.set_cursor(Pos::new(row, self.buffer.first_non_blank(row)));
                } else {
                    let at = if region.linewise {
                        self.buffer.insert_lines(region.start.row, "\n");
                        Pos::new(region.start.row, 0)
                    } else {
                        region.start
                    };
                    let end = self.buffer.insert(at, &register.text);
                    self.set_cursor(Pos::new(end.row, end.col.saturating_sub(1)));
                }
                self.store(removed, region.linewise, false, host);
            }
            VisualAction::Replace(ch) => {
                let region = self.visual_region(line);
                let (start, end) = if region.linewise {
                    (
                        Pos::new(region.start.row, 0),
                        Pos::new(region.end.row, self.buffer.line_len(region.end.row)),
                    )
                } else {
                    (region.start, region.end)
                };
                let text: String = self
                    .buffer
                    .slice(start, end)
                    .chars()
                    .map(|c| if c == '\n' { c } else { ch })
                    .collect();
                self.buffer.delete(start, end);
                self.buffer.insert(start, &text);
                self.mode = EditorMode::Normal;
                self.set_cursor(start);
            }
            VisualAction::Join => {
                let region = self.visual_region(line);
                self.mode = EditorMode::Normal;
                let last = region
                    .end
                    .row
                    .max(region.start.row + 1)
                    .min(self.buffer.last_row());
                self.join(region.start.row, last);
            }
            VisualAction::Switch { line: target } => {
                self.mode = if target == line {
                    EditorMode::Normal
                } else {
                    EditorMode::Visual { line: target }
                };
                if self.mode == EditorMode::Normal {
                    self.set_cursor(self.cursor);
                }
            }
            VisualAction::Exit => {
                self.mode = EditorMode::Normal;
                self.set_cursor(self.cursor);
            }
            VisualAction::Search { forward } => {
                self.forget_recorded(1);
                return Event::Search { forward };
            }
            VisualAction::CommandLine => {
                self.forget_recorded(1);
                self.mode = EditorMode::Normal;
                self.set_cursor(self.cursor);
                return Event::CommandLineOnSelection;
            }
            VisualAction::Jump => self.start_jump(None),
        }
        Event::None
    }

    fn visual_region(&self, line: bool) -> Region {
        let (start, end) = if self.anchor <= self.cursor {
            (self.anchor, self.cursor)
        } else {
            (self.cursor, self.anchor)
        };
        if line {
            return Region {
                start: Pos::new(start.row, 0),
                end: Pos::new(end.row, 0),
                linewise: true,
            };
        }
        let end = if end.col >= self.buffer.line_len(end.row) && end.row < self.buffer.last_row() {
            Pos::new(end.row + 1, 0)
        } else {
            Pos::new(end.row, (end.col + 1).min(self.buffer.line_len(end.row)))
        };
        Region {
            start,
            end,
            linewise: false,
        }
    }
}
