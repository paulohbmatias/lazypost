use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, ListState};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use super::frame::{pane_block, scrollbar};
use super::strip::Strip;
use crate::tui::actions::Action;
use crate::tui::app::App;
use crate::tui::highlight::search_contains;
use crate::tui::hits::Target;
use crate::tui::icons::Icon;
use crate::tui::pane::Focus;
use crate::tui::theme::{self, bold, fg, palette};
use crate::tui::tree::Row;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == Focus::Tree;
    let count = app.workspace.order.len();
    let plural = if count == 1 { "" } else { "s" };
    let block = pane_block("Collection", focused).title_bottom(Line::styled(
        format!(" {count} request{plural} "),
        fg(palette().muted),
    ));
    let inner = block.inner(area);
    app.hits.add(area, Target::Explorer);
    app.tree.height.set(inner.height);
    let rows = app.rows();
    let items: Vec<ListItem> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let marker = focused && index == app.tree.cursor;
            ListItem::new(row_line(app, row, usize::from(inner.width), marker))
        })
        .collect();
    let empty = items.is_empty();
    let list = List::new(items)
        .block(block)
        .highlight_style(theme::selection(focused));
    let mut state = ListState::default()
        .with_selected(app.tree.visible_cursor().filter(|_| !empty))
        .with_offset(app.tree.offset.get());
    frame.render_stateful_widget(list, area, &mut state);
    app.tree.offset.set(state.offset());
    let visible = rows.len().saturating_sub(state.offset());
    for line in 0..visible.min(usize::from(inner.height)) {
        let area = Rect::new(inner.x, inner.y + line as u16, inner.width, 1);
        app.hits
            .add(area, Target::ExplorerRow(state.offset() + line));
    }
    toolbar(frame, area, app);
    scrollbar(
        frame,
        area,
        rows.len(),
        state.offset(),
        usize::from(inner.height),
    );
}

fn toolbar(frame: &mut Frame, area: Rect, app: &App) {
    let mut strip = Strip::default();
    strip
        .icon_button(Icon::Add, Action::NewRequest)
        .icon_button(Icon::AddFolder, Action::NewFolder)
        .icon_button(Icon::CollapseAll, Action::CollapseAll);
    let border = Rect {
        x: area.x + 1,
        width: area.width.saturating_sub(2),
        height: 1,
        ..area
    };
    strip.render_right(frame, app, border);
}

fn row_line(app: &App, row: &Row, width: usize, marker: bool) -> Line<'static> {
    let indent = "│ ".repeat(row.depth);
    let cursor = Span::styled(if marker { "▌" } else { " " }, fg(palette().accent));
    let matched = search_contains(&row.name, &app.search.query);
    let name_style = |style: Style| {
        if matched {
            style.patch(theme::search_match())
        } else {
            style
        }
    };
    if row.is_dir {
        let (chevron, folder) = if row.expanded {
            (Icon::ChevronDown, Icon::FolderOpen)
        } else {
            (Icon::ChevronRight, Icon::Folder)
        };
        return Line::from(vec![
            cursor,
            Span::styled(indent, fg(palette().border)),
            Span::styled(format!("{} ", chevron.glyph()), fg(palette().muted)),
            Span::styled(folder.label(""), fg(palette().accent)),
            Span::styled(row.name.clone(), name_style(bold(palette().text))),
        ]);
    }
    let loaded = app.workspace.requests.get(&row.path);
    let (label, color) = match loaded.map(|l| &l.def) {
        Some(Ok(def)) => {
            let verb = def.verb();
            (theme::method_label(&verb), theme::method(&verb))
        }
        _ => ("ERR ".to_string(), palette().red),
    };
    let status = status_span(app, row);
    let left_width = 1 + indent.width() + 5 + row.name.width();
    let padding = width
        .saturating_sub(left_width + status.content.width() + 1)
        .max(1);
    let is_selected = app.selected.as_ref() == Some(&row.path);
    Line::from(vec![
        cursor,
        Span::styled(indent, fg(palette().border)),
        Span::styled(label, bold(color)),
        Span::raw(" "),
        Span::styled(
            row.name.clone(),
            name_style(if is_selected {
                bold(palette().text)
            } else {
                fg(palette().subtle)
            }),
        ),
        Span::raw(" ".repeat(padding)),
        status,
    ])
}

fn status_span(app: &App, row: &Row) -> Span<'static> {
    if app.running.contains_key(&row.path) {
        return Span::styled(app.spinner().to_string(), fg(palette().yellow));
    }
    match app.results.get(&row.path) {
        Some(output) => match (&output.response, output.is_success()) {
            (Some(response), true) => Span::styled(
                response.status.to_string(),
                fg(theme::status(response.status)),
            ),
            (Some(response), false) => {
                Span::styled(format!("✗{}", response.status), fg(palette().red))
            }
            (None, _) => Span::styled("✗", fg(palette().red)),
        },
        None => Span::raw(""),
    }
}
