use ratatui::layout::Rect;
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use super::frame::scrollbar;
use crate::tui::content::Content;
use crate::tui::highlight::mark_search;
use crate::tui::pane::Viewport;

pub struct ViewerOptions<'a> {
    pub wrap: bool,
    pub search: &'a str,
}

pub fn render(
    frame: &mut Frame,
    area: Rect,
    block: Block,
    content: &Content,
    viewport: &Viewport,
    options: ViewerOptions,
) {
    let inner = block.inner(area);
    viewport.height.set(inner.height);
    let len = content.len();
    let top = viewport.top.min(len.saturating_sub(1));
    let bottom = (top + usize::from(inner.height)).min(len);
    let lines: Vec<_> = (top..bottom)
        .map(|i| mark_search(content.line(i), options.search))
        .collect();
    let mut paragraph = Paragraph::new(lines).block(block);
    paragraph = if options.wrap {
        paragraph.wrap(Wrap { trim: false })
    } else {
        paragraph.scroll((0, viewport.left))
    };
    frame.render_widget(paragraph, area);
    scrollbar(frame, area, len, top, usize::from(inner.height));
}
