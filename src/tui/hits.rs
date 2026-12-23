use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use ratatui::layout::{Position, Rect};

use super::actions::Action;
use super::pane::{Focus, RequestTab, ResponseTab};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Pane(Focus),
    Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Perform(Action),
    Explorer,
    ExplorerRow(usize),
    Tab(PathBuf),
    CloseTab(PathBuf),
    RequestSection(RequestTab),
    ResponseSection(ResponseTab),
    Pane(Focus),
    Text(Surface),
    ExplorerEdge,
    SplitEdge,
    Outside,
    Accept,
    Dismiss,
    Popup,
    PopupRow(usize),
    Suggestion(usize),
}

#[derive(Debug, Default)]
pub struct Hits {
    areas: RefCell<Vec<(Rect, Target)>>,
    pointer: Cell<Option<Position>>,
}

impl Hits {
    pub fn clear(&self) {
        self.areas.borrow_mut().clear();
    }

    pub fn add(&self, area: Rect, target: Target) {
        self.areas.borrow_mut().push((area, target));
    }

    pub fn at(&self, position: Position) -> Option<(Rect, Target)> {
        self.areas
            .borrow()
            .iter()
            .rev()
            .find(|(area, _)| area.contains(position))
            .cloned()
    }

    pub fn point(&self, position: Option<Position>) {
        self.pointer.set(position);
    }

    pub fn hovers(&self, area: Rect) -> bool {
        self.pointer
            .get()
            .is_some_and(|position| area.contains(position))
    }

    #[cfg(test)]
    pub fn find(&self, target: &Target) -> Option<Rect> {
        self.areas
            .borrow()
            .iter()
            .rev()
            .find(|(_, candidate)| candidate == target)
            .map(|(area, _)| *area)
    }
}
