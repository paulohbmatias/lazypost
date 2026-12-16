use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

use crate::tui::picker::Picker;
use crate::tui::render::frame::popup_block;
use crate::tui::render::layout::centered;
use crate::tui::theme::{self, bold, fg, MAGENTA, MUTED, TEXT, YELLOW};

pub fn render(frame: &mut Frame, area: Rect, picker: &Picker) {
    let popup = centered(area, 64, 60);
    frame.render_widget(Clear, popup);
    let [input_area, list_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(1)]).areas(popup);

    let counter = format!(" {}/{} ", picker.matches.len(), picker.items.len());
    let input = Paragraph::new(Line::from(vec![
        Span::styled("> ", bold(MAGENTA)),
        Span::styled(picker.query.text().to_string(), fg(TEXT)),
    ]))
    .block(popup_block(picker.title).title(Line::styled(counter, fg(MUTED)).right_aligned()));
    frame.render_widget(input, input_area);
    frame.set_cursor_position(Position::new(
        input_area.x + 3 + picker.query.cursor_column(),
        input_area.y + 1,
    ));

    let items: Vec<ListItem> = picker
        .matches
        .iter()
        .map(|index| {
            let item = &picker.items[*index];
            let mut spans = Vec::new();
            if let Some(badge) = &item.badge {
                let color = if badge == "●" {
                    YELLOW
                } else {
                    theme::method(badge)
                };
                spans.push(Span::styled(
                    format!("{} ", theme::method_label(badge)),
                    bold(color),
                ));
            }
            spans.push(Span::styled(item.label.clone(), fg(TEXT)));
            spans.push(Span::styled(format!("  {}", item.detail), fg(MUTED)));
            ListItem::new(Line::from(spans))
        })
        .collect();
    let list = List::new(items)
        .block(popup_block("Results"))
        .highlight_style(theme::selection(true))
        .highlight_symbol("▌");
    let mut state =
        ListState::default().with_selected((!picker.matches.is_empty()).then_some(picker.cursor));
    frame.render_stateful_widget(list, list_area, &mut state);
}
