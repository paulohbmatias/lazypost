use ratatui::layout::{Margin, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Padding, Scrollbar, ScrollbarOrientation, ScrollbarState,
};
use ratatui::Frame;

use super::strip::Strip;
use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::pane::Tab;
use crate::tui::theme::{badge, bold, border, fg, palette};

pub fn title(text: &str, focused: bool) -> Line<'static> {
    let style = if focused {
        badge(palette().accent)
    } else {
        bold(palette().subtle)
    };
    Line::from(Span::styled(format!(" {text} "), style))
}

pub fn pane_block<'a>(text: &str, focused: bool) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(border(focused))
        .title(title(text, focused))
        .padding(Padding::horizontal(1))
}

pub fn popup_block<'a>(text: &str) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(palette().accent))
        .style(Style::new().bg(palette().mantle).fg(palette().text))
        .title(title(text, true))
        .padding(Padding::horizontal(1))
}

pub fn rule(frame: &mut Frame, area: Rect) {
    frame.render_widget(
        Line::styled("─".repeat(usize::from(area.width)), fg(palette().border)),
        area,
    );
}

pub fn key_hint(key: &str) -> Span<'static> {
    Span::styled(
        format!(" {key} "),
        bold(palette().accent).bg(palette().surface),
    )
}

pub fn sections<T: Tab>(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    current: T,
    focused: bool,
    target: impl Fn(T) -> Target,
) {
    let mut strip = Strip::default();
    strip.push(Span::raw(" "));
    for tab in T::ALL {
        let style = match (*tab == current, focused) {
            (true, true) => badge(palette().accent),
            (true, false) => bold(palette().text).bg(palette().surface),
            (false, _) => fg(palette().muted),
        };
        strip.target(
            target(*tab),
            vec![Span::styled(format!(" {} ", tab.title()), style)],
        );
    }
    strip.push(Span::raw(" "));
    let border = Rect {
        x: area.x + 1,
        width: area.width.saturating_sub(2),
        height: 1,
        ..area
    };
    strip.render_right(frame, app, border);
}

pub fn popup_rows(app: &App, area: Rect, offset: usize, len: usize) {
    let visible = len.saturating_sub(offset).min(usize::from(area.height));
    for row in 0..visible {
        let line = Rect {
            y: area.y + row as u16,
            height: 1,
            ..area
        };
        app.hits.add(line, Target::PopupRow(offset + row));
    }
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
            .track_symbol(Some("│"))
            .thumb_symbol("┃")
            .track_style(fg(palette().border))
            .thumb_style(fg(palette().accent)),
        area.inner(Margin {
            vertical: 1,
            horizontal: 0,
        }),
        &mut state,
    );
}
