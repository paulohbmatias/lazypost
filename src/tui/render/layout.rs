use ratatui::layout::{Constraint, Layout, Rect};

const EXPLORER_WIDTH: u16 = 34;
const MIN_DETAIL_WIDTH: u16 = 40;

pub struct Areas {
    pub header: Rect,
    pub explorer: Option<Rect>,
    pub request: Rect,
    pub response: Rect,
    pub status: Rect,
    pub command: Rect,
}

impl Areas {
    pub fn compute(area: Rect, show_explorer: bool) -> Areas {
        let [header, main, status, command] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        let explorer_width = EXPLORER_WIDTH.min(main.width.saturating_sub(MIN_DETAIL_WIDTH));
        let (explorer, detail) = if show_explorer && explorer_width >= 16 {
            let [explorer, detail] =
                Layout::horizontal([Constraint::Length(explorer_width), Constraint::Min(1)])
                    .areas(main);
            (Some(explorer), detail)
        } else {
            (None, main)
        };
        let [request, response] =
            Layout::vertical([Constraint::Percentage(42), Constraint::Percentage(58)])
                .areas(detail);
        Areas {
            header,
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
