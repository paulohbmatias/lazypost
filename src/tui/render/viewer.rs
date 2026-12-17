use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use super::frame::scrollbar;
use crate::tui::content::Content;
use crate::tui::highlight::mark_search;
use crate::tui::pane::Viewport;
use crate::tui::theme::{fg, palette};

pub struct ViewerOptions<'a> {
    pub wrap: bool,
    pub search: &'a str,
    pub numbers: bool,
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
    frame.render_widget(block, area);
    viewport.height.set(inner.height);
    let len = content.len();
    let top = viewport.top.min(len.saturating_sub(1));
    let bottom = (top + usize::from(inner.height)).min(len);
    let lines: Vec<_> = (top..bottom)
        .map(|i| mark_search(content.line(i), options.search))
        .collect();
    let text_area = if options.numbers && !options.wrap && len > 1 {
        let gutter = (len.to_string().len() + 2) as u16;
        let numbers: Vec<Line> = (top..bottom)
            .map(|i| {
                Line::styled(
                    format!("{:>w$}  ", i + 1, w = usize::from(gutter) - 2),
                    fg(palette().border),
                )
            })
            .collect();
        frame.render_widget(
            Paragraph::new(numbers),
            Rect {
                width: gutter.min(inner.width),
                ..inner
            },
        );
        Rect {
            x: inner.x + gutter.min(inner.width),
            width: inner.width.saturating_sub(gutter),
            ..inner
        }
    } else {
        inner
    };
    let paragraph = Paragraph::new(lines);
    let paragraph = if options.wrap {
        paragraph.wrap(Wrap { trim: false })
    } else {
        paragraph.scroll((0, viewport.left))
    };
    frame.render_widget(paragraph, text_area);
    scrollbar(frame, area, len, top, usize::from(inner.height));
}
