use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, List, ListItem, ListState};
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::render::frame::{popup_block, popup_rows};
use crate::tui::render::layout::centered;
use crate::tui::theme::{self, fg, palette};
use crate::vars::Scope;

pub fn render(frame: &mut Frame, area: Rect, app: &App, cursor: usize) {
    let popup = centered(area, 72, 64);
    frame.render_widget(Clear, popup);
    app.hits.add(popup, Target::Popup);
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
            let source_color = if Scope::stored_in(&entry.source).is_some() {
                palette().green
            } else {
                palette().magenta
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{:<name_width$}  ", entry.name),
                    fg(palette().accent),
                ),
                Span::styled(format!("{:<18}", entry.source), fg(source_color)),
                Span::styled(entry.value.clone(), fg(palette().text)),
            ]))
        })
        .collect();
    let block = popup_block("Variables").title_bottom(Line::styled(
        " ⏎ full value · d remove a saved one · y copy value · q close ",
        fg(palette().muted),
    ));
    let rows = block.inner(popup);
    let list = List::new(items)
        .block(block)
        .highlight_style(theme::selection(true));
    let mut state = ListState::default().with_selected((!entries.is_empty()).then_some(cursor));
    frame.render_stateful_widget(list, popup, &mut state);
    popup_rows(app, rows, state.offset(), entries.len());
}
