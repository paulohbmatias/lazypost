use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, List, ListItem, ListState};
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::render::frame::popup_block;
use crate::tui::render::layout::centered;
use crate::tui::theme::{self, fg, BLUE, GREEN, MAGENTA, MUTED, TEXT};
use crate::vars::RUNTIME_LAYER;

pub fn render(frame: &mut Frame, area: Rect, app: &App, cursor: usize) {
    let popup = centered(area, 72, 64);
    frame.render_widget(Clear, popup);
    let entries = app.vars_for(app.selected.as_deref()).entries();
    let name_width = entries
        .iter()
        .map(|e| e.name.chars().count())
        .max()
        .unwrap_or(0)
        .min(28);
    let items: Vec<ListItem> = entries
        .iter()
        .map(|entry| {
            let source_color = if entry.source == RUNTIME_LAYER {
                GREEN
            } else {
                MAGENTA
            };
            ListItem::new(Line::from(vec![
                Span::styled(format!("{:<name_width$}  ", entry.name), fg(BLUE)),
                Span::styled(format!("{:<14}", entry.source), fg(source_color)),
                Span::styled(entry.value.clone(), fg(TEXT)),
            ]))
        })
        .collect();
    let block = popup_block("Variables").title_bottom(Line::styled(
        " d remove runtime var · y copy value · q close ",
        fg(MUTED),
    ));
    let list = List::new(items)
        .block(block)
        .highlight_style(theme::selection(true));
    let mut state = ListState::default().with_selected((!entries.is_empty()).then_some(cursor));
    frame.render_stateful_widget(list, popup, &mut state);
}
