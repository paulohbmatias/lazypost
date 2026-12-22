use super::buffer::{Buffer, Pos};

const LIMIT: usize = 500;

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub buffer: Buffer,
    pub cursor: Pos,
}

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl History {
    pub fn record(&mut self, before: Snapshot) {
        self.undo.push(before);
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn depth(&self) -> usize {
        self.undo.len()
    }

    pub fn merge_since(&mut self, depth: usize, start: Snapshot, current: &Buffer) {
        if self.undo.len() <= depth {
            return;
        }
        self.undo.truncate(depth);
        if start.buffer != *current {
            self.undo.push(start);
        }
    }

    pub fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let previous = self.undo.pop()?;
        self.redo.push(current);
        Some(previous)
    }

    pub fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let next = self.redo.pop()?;
        self.undo.push(current);
        Some(next)
    }
}
