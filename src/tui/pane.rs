use std::cell::Cell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Tree,
    Request,
    Response,
}

pub trait Tab: Copy + PartialEq + 'static {
    const ALL: &'static [Self];

    fn title(self) -> &'static str;

    fn cycled(self, step: isize) -> Self {
        let len = Self::ALL.len() as isize;
        let index = Self::ALL.iter().position(|t| *t == self).unwrap_or(0) as isize;
        Self::ALL[(index + step).rem_euclid(len) as usize]
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|tab| tab.title().eq_ignore_ascii_case(name))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestTab {
    Overview,
    Source,
    Preview,
}

impl Tab for RequestTab {
    const ALL: &'static [Self] = &[
        RequestTab::Overview,
        RequestTab::Source,
        RequestTab::Preview,
    ];

    fn title(self) -> &'static str {
        match self {
            RequestTab::Overview => "Overview",
            RequestTab::Source => "YAML",
            RequestTab::Preview => "Resolved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseTab {
    Body,
    Headers,
    Tests,
    Console,
    Sent,
}

impl Tab for ResponseTab {
    const ALL: &'static [Self] = &[
        ResponseTab::Body,
        ResponseTab::Headers,
        ResponseTab::Tests,
        ResponseTab::Console,
        ResponseTab::Sent,
    ];

    fn title(self) -> &'static str {
        match self {
            ResponseTab::Body => "Body",
            ResponseTab::Headers => "Headers",
            ResponseTab::Tests => "Tests",
            ResponseTab::Console => "Console",
            ResponseTab::Sent => "Sent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Down,
    Up,
    Left,
    Right,
    HalfDown,
    HalfUp,
    PageDown,
    PageUp,
    Top,
    Bottom,
    LineStart,
}

const PAN_STEP: u16 = 4;

#[derive(Debug, Default)]
pub struct Viewport {
    pub top: usize,
    pub left: u16,
    pub height: Cell<u16>,
}

impl Viewport {
    pub fn reset(&mut self) {
        self.top = 0;
        self.left = 0;
    }

    pub fn apply(&mut self, motion: Motion, count: usize, len: usize, wrap: bool) {
        let page = usize::from(self.height.get()).max(1);
        let delta = match motion {
            Motion::Down => count as isize,
            Motion::Up => -(count as isize),
            Motion::HalfDown => (page / 2 * count) as isize,
            Motion::HalfUp => -((page / 2 * count) as isize),
            Motion::PageDown => (page * count) as isize,
            Motion::PageUp => -((page * count) as isize),
            Motion::Top => -(self.top as isize),
            Motion::Bottom => len as isize,
            Motion::Left => {
                self.left = self
                    .left
                    .saturating_sub(PAN_STEP.saturating_mul(count as u16));
                0
            }
            Motion::Right => {
                self.left = self
                    .left
                    .saturating_add(PAN_STEP.saturating_mul(count as u16));
                0
            }
            Motion::LineStart => {
                self.left = 0;
                0
            }
        };
        let max = self.max_top(len, wrap) as isize;
        self.top = (self.top as isize + delta).clamp(0, max.max(0)) as usize;
    }

    pub fn show_line(&mut self, line: usize, len: usize, wrap: bool) {
        self.top = line.min(self.max_top(len, wrap));
    }

    fn max_top(&self, len: usize, wrap: bool) -> usize {
        if wrap {
            len.saturating_sub(1)
        } else {
            len.saturating_sub(usize::from(self.height.get()))
        }
    }
}

#[derive(Debug)]
pub struct Pane<T: Tab> {
    pub tab: T,
    pub viewport: Viewport,
}

impl<T: Tab> Pane<T> {
    pub fn new(tab: T) -> Pane<T> {
        Pane {
            tab,
            viewport: Viewport::default(),
        }
    }

    pub fn cycle_tab(&mut self, step: isize) {
        self.tab = self.tab.cycled(step);
        self.viewport.reset();
    }
}
