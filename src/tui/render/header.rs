use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use crate::tui::actions::OpenTab;
use crate::tui::app::App;
use crate::tui::theme::{self, badge, bold, fg, palette};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    frame.render_widget(Block::new().style(Style::new().bg(palette().mantle)), area);
    let mut spans = vec![
        Span::styled(" ◆ lazypost ", badge(palette().accent)),
        Span::styled(
            format!(" {} ", app.workspace.name()),
            bold(palette().text).bg(palette().surface),
        ),
        Span::styled("▾ ", fg(palette().muted).bg(palette().surface)),
        Span::raw("  "),
    ];
    let used: usize = spans.iter().map(|s| s.content.width()).sum();
    let available = usize::from(area.width).saturating_sub(used + 1);
    spans.extend(tab_spans(app, available));
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn tab_spans(app: &App, available: usize) -> Vec<Span<'static>> {
    let tabs = app.open_tabs();
    let active = tabs
        .iter()
        .position(|tab| app.selected.as_ref() == Some(&tab.path));
    let rendered: Vec<Vec<Span<'static>>> = tabs
        .iter()
        .map(|tab| tab_label(app, tab, Some(&tab.path) == app.selected.as_ref()))
        .collect();
    let widths: Vec<usize> = rendered
        .iter()
        .map(|spans| spans.iter().map(|s| s.content.width()).sum::<usize>() + 1)
        .collect();
    let mut first = 0;
    let last_needed = active.unwrap_or(0);
    while first < last_needed && widths[first..=last_needed].iter().sum::<usize>() + 2 > available {
        first += 1;
    }
    let mut out = Vec::new();
    let mut used = 0;
    if first > 0 {
        out.push(Span::styled("‹ ", fg(palette().muted)));
        used += 2;
    }
    for (index, spans) in rendered.into_iter().enumerate().skip(first) {
        if used + widths[index] > available {
            out.push(Span::styled(" ›", fg(palette().muted)));
            break;
        }
        used += widths[index];
        out.extend(spans);
        out.push(Span::raw(" "));
    }
    if tabs.is_empty() {
        out.push(Span::styled(
            "no open requests",
            fg(palette().muted).add_modifier(Modifier::ITALIC),
        ));
    }
    out
}

fn tab_label(app: &App, tab: &OpenTab, active: bool) -> Vec<Span<'static>> {
    let background = if active {
        palette().surface
    } else {
        palette().mantle
    };
    let base = Style::new().bg(background);
    let (method, color) = match app.workspace.request(&tab.path) {
        Some(def) => (theme::method_label(&def.method), theme::method(&def.method)),
        None => ("ERR ".to_string(), palette().red),
    };
    let mut name_style = if active {
        base.fg(palette().text).add_modifier(Modifier::BOLD)
    } else {
        base.fg(palette().subtle)
    };
    if !tab.pinned {
        name_style = name_style.add_modifier(Modifier::ITALIC);
    }
    let method_style = if active {
        base.fg(color).add_modifier(Modifier::BOLD)
    } else {
        base.fg(color)
    };
    let mut spans = vec![
        Span::styled(if active { "▎" } else { " " }, base.fg(palette().accent)),
        Span::styled(method.trim_end().to_string(), method_style),
        Span::styled(" ", base),
        Span::styled(app.workspace.request_name(&tab.path), name_style),
    ];
    let editing = app
        .editor
        .as_ref()
        .is_some_and(|editor| editor.path() == tab.path && editor.is_modified());
    let marker = if editing {
        Some(Span::styled(" ●", base.fg(palette().yellow)))
    } else if app.running.contains_key(&tab.path) {
        Some(Span::styled(
            format!(" {}", app.spinner()),
            base.fg(palette().yellow),
        ))
    } else {
        app.results.get(&tab.path).map(|output| {
            let color = if output.is_success() {
                palette().green
            } else {
                palette().red
            };
            Span::styled(" •", base.fg(color))
        })
    };
    spans.extend(marker);
    spans.push(Span::styled(" ", base));
    spans
}
