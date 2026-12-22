use std::cell::Cell;

use ratatui::layout::{Constraint, Layout, Rect};

const EXPLORER_WIDTH: u16 = 36;
const MIN_EXPLORER_WIDTH: u16 = 16;
const MIN_DETAIL_WIDTH: u16 = 40;
const REQUEST_SHARE: u16 = 42;
const SHARES: std::ops::RangeInclusive<u16> = 15..=85;

#[derive(Debug, Default)]
pub struct Sizes {
    explorer: Option<u16>,
    split: Option<u16>,
    main: Cell<Rect>,
}

impl Sizes {
    pub fn restore(&mut self, explorer: Option<u16>, split: Option<u16>) {
        self.explorer = explorer;
        self.split = split.map(|share| share.clamp(*SHARES.start(), *SHARES.end()));
    }

    pub fn explorer(&self) -> Option<u16> {
        self.explorer
    }

    pub fn split(&self) -> Option<u16> {
        self.split
    }

    pub fn drag_explorer(&mut self, column: u16) {
        let main = self.main.get();
        let largest = main
            .width
            .saturating_sub(MIN_DETAIL_WIDTH)
            .max(MIN_EXPLORER_WIDTH);
        let width = (column + 1).saturating_sub(main.x);
        self.explorer = Some(width.clamp(MIN_EXPLORER_WIDTH, largest));
    }

    pub fn drag_split(&mut self, row: u16) {
        let main = self.main.get();
        let above = u32::from(row.saturating_sub(main.y));
        let share = above * 100 / u32::from(main.height.max(1));
        self.split = Some((share as u16).clamp(*SHARES.start(), *SHARES.end()));
    }
}

pub struct Areas {
    pub header: Rect,
    pub tabs: Rect,
    pub explorer: Option<Rect>,
    pub request: Rect,
    pub response: Rect,
    pub status: Rect,
    pub command: Rect,
}

impl Areas {
    pub fn compute(area: Rect, show_explorer: bool, sizes: &Sizes) -> Areas {
        let [header, tabs, main, status, command] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        sizes.main.set(main);
        let explorer_width = sizes
            .explorer
            .unwrap_or(EXPLORER_WIDTH)
            .min(main.width.saturating_sub(MIN_DETAIL_WIDTH));
        let (explorer, detail) = if show_explorer && explorer_width >= MIN_EXPLORER_WIDTH {
            let [explorer, detail] =
                Layout::horizontal([Constraint::Length(explorer_width), Constraint::Min(1)])
                    .areas(main);
            (Some(explorer), detail)
        } else {
            (None, main)
        };
        let share = sizes.split.unwrap_or(REQUEST_SHARE);
        let [request, response] = Layout::vertical([
            Constraint::Percentage(share),
            Constraint::Percentage(100 - share),
        ])
        .areas(detail);
        Areas {
            header,
            tabs,
            explorer,
            request,
            response,
            status,
            command,
        }
    }
}

pub fn centered(area: Rect, width_percent: u16, height_percent: u16) -> Rect {
    let width = (area.width * width_percent / 100).max(30).min(area.width);
    let height = (area.height * height_percent / 100).max(8).min(area.height);
    sized(area, width, height)
}

pub fn sized(area: Rect, width: u16, height: u16) -> Rect {
    let (width, height) = (width.min(area.width), height.min(area.height));
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}
