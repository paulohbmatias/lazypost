use std::collections::BTreeMap;

use super::buffer::Pos;

pub const PREVIOUS: char = '\'';
pub const SELECTION_START: char = '<';
pub const SELECTION_END: char = '>';

#[derive(Debug, Default)]
pub struct Marks {
    places: BTreeMap<char, Pos>,
}

pub fn is_mark(name: char) -> bool {
    name.is_ascii_lowercase() || matches!(name, PREVIOUS | '`' | SELECTION_START | SELECTION_END)
}

impl Marks {
    pub fn set(&mut self, name: char, pos: Pos) {
        self.places.insert(name, pos);
    }

    pub fn get(&self, name: char) -> Option<Pos> {
        let name = if name == '`' { PREVIOUS } else { name };
        self.places.get(&name).copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = (char, Pos)> + '_ {
        self.places.iter().map(|(name, pos)| (*name, *pos))
    }

    pub fn follow(&mut self, before: &[String], after: &[String]) {
        if self.places.is_empty() || before.len() == after.len() {
            return;
        }
        let shared = before.len().min(after.len());
        let start = (0..shared)
            .take_while(|&row| before[row] == after[row])
            .count();
        let end = (0..shared - start)
            .take_while(|back| before[before.len() - 1 - back] == after[after.len() - 1 - back])
            .count();
        let old_end = before.len() - end;
        let new_end = after.len() - end;
        self.places.retain(|_, pos| {
            if pos.row >= old_end {
                pos.row = pos.row - old_end + new_end;
                return true;
            }
            pos.row < start.max(new_end)
        });
    }
}
