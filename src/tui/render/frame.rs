use ratatui::layout::{Margin, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Scrollbar, ScrollbarOrientation, ScrollbarState};
use ratatui::Frame;

use crate::tui::pane::Tab;
use crate::tui::theme::{badge, bold, border, fg, BLUE, BORDER, MUTED, SUBTLE};

pub fn pane_block<'a>(title: &str, focused: bool) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(border(focused))
        .title(Line::from(Span::styled(
            format!(" {title} "),
            bold(if focused { BLUE } else { SUBTLE }),
        )))
}

pub fn popup_block<'a>(title: &str) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(BLUE))
        .title(Line::from(Span::styled(format!(" {title} "), bold(BLUE))))
}

pub fn tabs<T: Tab>(current: T, focused: bool) -> Line<'static> {
    let mut spans = Vec::new();
    for tab in T::ALL {
        let style = if *tab == current {
            badge(if focused { BLUE } else { MUTED })
        } else {
            fg(SUBTLE)
        };
        spans.push(Span::styled(format!(" {} ", tab.title()), style));
        spans.push(Span::raw(" "));
    }
    Line::from(spans)
}

pub fn scrollbar(frame: &mut Frame, area: Rect, len: usize, position: usize, visible: usize) {
    if len <= visible {
        return;
    }
    let mut state = ScrollbarState::new(len.saturating_sub(visible)).position(position);
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(None)
            .end_symbol(None)
            .track_style(fg(BORDER))
            .thumb_style(fg(MUTED)),
        area.inner(Margin {
            vertical: 1,
            horizontal: 0,
        }),
        &mut state,
    );
}
