use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::picker::Picker;
use crate::tui::render::frame::{popup_block, popup_rows, rule};
use crate::tui::render::layout::centered;
use crate::tui::theme::{self, bold, fg, palette};

pub fn render(frame: &mut Frame, area: Rect, app: &App, picker: &Picker) {
    let popup = centered(area, 64, 60);
    frame.render_widget(Clear, popup);
    app.hits.add(popup, Target::Popup);
    let counter = format!(" {}/{} ", picker.matches.len(), picker.items.len());
    let block =
        popup_block(picker.title).title(Line::styled(counter, fg(palette().muted)).right_aligned());
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let [input_area, rule_area, list_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .areas(inner);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("❯ ", bold(palette().accent)),
            Span::styled(picker.query.text().to_string(), fg(palette().text)),
        ])),
        input_area,
    );
    frame.set_cursor_position(Position::new(
        input_area.x + 2 + picker.query.cursor_column(),
        input_area.y,
    ));
    rule(frame, rule_area);

    let has_badges = picker.items.iter().any(|item| item.badge.is_some());
    let items: Vec<ListItem> = picker
        .matches
        .iter()
        .map(|index| {
            let item = &picker.items[*index];
            let mut spans = Vec::new();
            if let Some(badge) = &item.badge {
                let color = if badge == "●" {
                    palette().green
                } else {
                    theme::method(badge)
                };
                spans.push(Span::styled(
                    format!("{} ", theme::method_label(badge)),
                    bold(color),
                ));
            } else if has_badges {
                spans.push(Span::raw("     "));
            }
            spans.push(Span::styled(item.label.clone(), fg(palette().text)));
            spans.push(Span::styled(
                format!("  {}", item.detail),
                fg(palette().muted),
            ));
            ListItem::new(Line::from(spans))
        })
        .collect();
    let list = List::new(items)
        .highlight_style(theme::selection(true))
        .highlight_symbol("▌ ");
    let mut state =
        ListState::default().with_selected((!picker.matches.is_empty()).then_some(picker.cursor));
    frame.render_stateful_widget(list, list_area, &mut state);
    popup_rows(app, list_area, state.offset(), picker.matches.len());
}
