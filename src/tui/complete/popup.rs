use super::fuzzy::{matched, Match};
use super::{Found, Suggestion};

#[derive(Debug)]
pub struct Popup {
    found: Found,
    matches: Vec<(usize, Match)>,
    cursor: usize,
    moved: bool,
}

pub struct Choice {
    pub start: usize,
    pub end: usize,
    pub item: Suggestion,
}

impl Popup {
    pub fn new(found: Found, manual: bool) -> Option<Popup> {
        let mut matches: Vec<(usize, Match)> = found
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| Some((index, matched(&item.label, &found.query)?)))
            .collect();
        matches.sort_by_key(|(_, found)| std::cmp::Reverse(found.score));
        let is_typed = |(index, _): &(usize, Match)| {
            let item = &found.items[*index];
            item.label == found.query && item.insert == found.query
        };
        if matches.is_empty() || (!manual && matches.iter().any(is_typed)) {
            return None;
        }
        Some(Popup {
            found,
            matches,
            cursor: 0,
            moved: false,
        })
    }

    pub fn len(&self) -> usize {
        self.matches.len()
    }

    pub fn typed(&self) -> usize {
        self.found.query.chars().count()
    }

    pub fn selected(&self) -> Option<usize> {
        self.accepts_enter().then_some(self.cursor)
    }

    pub fn is_moved(&self) -> bool {
        self.moved
    }

    pub fn accepts_enter(&self) -> bool {
        self.moved || !self.found.passive
    }

    pub fn move_by(&mut self, delta: isize) {
        let starts = !self.accepts_enter() && delta > 0;
        self.moved = true;
        if !starts {
            let len = self.matches.len() as isize;
            self.cursor = (self.cursor as isize + delta).rem_euclid(len) as usize;
        }
    }

    pub fn move_to(&mut self, row: usize) {
        self.moved = true;
        self.cursor = row.min(self.matches.len() - 1);
    }

    pub fn rows(&self) -> impl Iterator<Item = (&Suggestion, &[usize])> {
        self.matches
            .iter()
            .map(|(index, found)| (&self.found.items[*index], found.columns.as_slice()))
    }

    pub fn current(&self) -> &Suggestion {
        &self.found.items[self.matches[self.cursor].0]
    }

    pub fn choice(&self) -> Choice {
        let item = self.current().clone();
        Choice {
            start: self.found.start.saturating_sub(item.back),
            end: self.found.end,
            item,
        }
    }

    #[cfg(test)]
    pub fn labels(&self) -> Vec<&str> {
        self.rows().map(|(item, _)| item.label.as_str()).collect()
    }
}
