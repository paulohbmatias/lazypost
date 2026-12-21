use std::collections::HashSet;

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::buffer::Pos;
use super::command::{ctrl, plain_char, Operator};
use super::motion::occurrences;
use super::normal::Region;
use super::register::Host;
use super::view::{column_of, ScreenRow};
use super::{Editor, EditorMode, Event};

const LABELS: &str = "asdfghjklqwertyuiopzxcvbnmASDFGHJKLQWERTYUIOPZXCVBNM";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Label {
    pub key: char,
    pub col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    pub start: Pos,
    pub len: usize,
    pub label: Option<Label>,
}

#[derive(Debug, Default)]
pub struct Jump {
    operator: Option<Operator>,
    query: String,
    matches: Vec<Match>,
}

impl Jump {
    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn matches_in(&self, row: usize) -> impl Iterator<Item = &Match> {
        self.matches
            .iter()
            .filter(move |found| found.start.row == row)
    }

    fn labeled(&self, key: char) -> Option<Pos> {
        self.matches
            .iter()
            .find(|found| found.label.is_some_and(|label| label.key == key))
            .map(|found| found.start)
    }

    fn next_after(&self, cursor: Pos) -> Option<Pos> {
        let mut others = self.matches.iter().map(|found| found.start);
        others
            .clone()
            .find(|start| *start > cursor)
            .or_else(|| others.find(|start| *start != cursor))
    }
}

impl Editor {
    pub fn jump(&self) -> Option<&Jump> {
        self.jump.as_ref()
    }

    pub(super) fn start_jump(&mut self, operator: Option<Operator>) {
        self.dot_eligible = false;
        self.jump = Some(Jump {
            operator,
            ..Jump::default()
        });
    }

    pub(super) fn jump_key(&mut self, key: KeyEvent, host: &mut dyn Host) -> Event {
        let Some(mut jump) = self.jump.take() else {
            return Event::None;
        };
        if ctrl(&key) {
            return Event::None;
        }
        match key.code {
            KeyCode::Enter => {
                if let Some(target) = jump.next_after(self.cursor) {
                    self.land(jump.operator, target, host);
                }
                return Event::None;
            }
            KeyCode::Backspace => {
                if jump.query.pop().is_none() {
                    return Event::None;
                }
            }
            _ => {
                let Some(typed) = plain_char(&key) else {
                    return Event::None;
                };
                if let Some(target) = jump.labeled(typed) {
                    self.land(jump.operator, target, host);
                    return Event::None;
                }
                jump.query.push(typed);
            }
        }
        jump.matches = self.visible_matches(&jump.query);
        if jump.matches.is_empty() && !jump.query.is_empty() {
            return Event::Message(format!("not on screen: {}", jump.query));
        }
        self.jump = Some(jump);
        Event::None
    }

    fn land(&mut self, operator: Option<Operator>, target: Pos, host: &mut dyn Host) {
        let Some(operator) = operator else {
            self.cursor = target;
            self.want_col = target.col;
            self.jumped = true;
            return;
        };
        let region = Region {
            start: self.cursor.min(target),
            end: self.cursor.max(target),
            linewise: false,
        };
        self.apply(operator, region, host);
        if operator == Operator::Change {
            self.mode = EditorMode::Insert;
        }
    }

    fn visible_matches(&self, query: &str) -> Vec<Match> {
        let rows = self
            .layout()
            .screen_rows(self.view.top(), self.view.height());
        let len = query.chars().count();
        let mut matches: Vec<Match> = rows
            .iter()
            .filter(|screen| screen.first)
            .flat_map(|screen| {
                occurrences(self.buffer.line(screen.row), query)
                    .into_iter()
                    .map(|col| Pos::new(screen.row, col))
            })
            .filter(|start| self.is_on_screen(&rows, *start))
            .map(|start| Match {
                start,
                len,
                label: None,
            })
            .collect();
        self.assign_labels(&rows, &mut matches);
        matches
    }

    fn assign_labels(&self, rows: &[ScreenRow], matches: &mut [Match]) {
        let continuations: HashSet<char> = matches
            .iter()
            .filter_map(|found| {
                self.buffer
                    .char_at(Pos::new(found.start.row, found.start.col + found.len))
            })
            .flat_map(|next| next.to_lowercase().chain(next.to_uppercase()))
            .collect();
        let labels = LABELS.chars().filter(|key| !continuations.contains(key));
        let mut nearest: Vec<&mut Match> = matches
            .iter_mut()
            .filter(|found| found.start != self.cursor)
            .collect();
        nearest.sort_by_key(|found| {
            (
                found.start.row.abs_diff(self.cursor.row),
                found.start.col.abs_diff(self.cursor.col),
            )
        });
        for (found, key) in nearest.into_iter().zip(labels) {
            let after = Pos::new(found.start.row, found.start.col + found.len);
            let col = if self.is_on_screen(rows, after) {
                after.col
            } else {
                after.col - 1
            };
            found.label = Some(Label { key, col });
        }
    }

    fn is_on_screen(&self, rows: &[ScreenRow], pos: Pos) -> bool {
        let line = self.buffer.line(pos.row);
        let len = self.buffer.line_len(pos.row);
        let left = if self.wrap { 0 } else { self.view.left() };
        rows.iter().any(|screen| {
            let inside = (screen.start..screen.end).contains(&pos.col)
                || (pos.col == len && screen.end == len);
            if screen.row != pos.row || !inside {
                return false;
            }
            let column = column_of(line, pos.col) - column_of(line, screen.start);
            (left..left + self.view.width()).contains(&column)
        })
    }
}
