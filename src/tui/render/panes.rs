use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph};
use ratatui::Frame;

use super::buffer::{self, BufferView};
use super::frame::{key_hint, pane_block, rule, tabs};
use crate::http::format_size;
use crate::tui::app::App;
use crate::tui::highlight::with_placeholders;
use crate::tui::mode::Mode;
use crate::tui::pane::Focus;
use crate::tui::theme::{self, badge, bold, fg, palette};

const HEADER_ROWS: u16 = 2;

pub fn render_request(frame: &mut Frame, area: Rect, app: &App) {
    if let Some(editor) = &app.editor {
        return super::editor::render(frame, area, app, editor);
    }
    let focused = app.focus == Focus::Request;
    let mut block =
        pane_block("Request", focused).title(tabs(app.request.tab, focused).right_aligned());
    if let Some(path) = &app.selected {
        block = block.title_bottom(Line::styled(
            format!(" {} ", app.workspace.relative(path)),
            fg(palette().muted),
        ));
    }
    let url_bar = url_bar(app);
    if url_bar.is_some() {
        block = block.padding(Padding::new(1, 1, HEADER_ROWS, 0));
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    reader(frame, area, inner, app, Focus::Request);
    if let Some(line) = url_bar {
        header(frame, inner, line);
    }
}

pub fn render_response(frame: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == Focus::Response;
    let mut block =
        pane_block("Response", focused).title(tabs(app.response.tab, focused).right_aligned());
    let Some(summary) = summary(app) else {
        return empty_response(frame, area, app, block);
    };
    if let Some(at) = app.result().and_then(|output| output.finished_at) {
        block = block.title_bottom(
            Line::styled(format!(" {} ", at.format("%H:%M:%S")), fg(palette().muted))
                .right_aligned(),
        );
    }
    block = block.padding(Padding::new(1, 1, HEADER_ROWS, 0));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    reader(frame, area, inner, app, Focus::Response);
    header(frame, inner, summary);
}

fn header(frame: &mut Frame, inner: Rect, line: Line<'static>) {
    let top = Rect {
        y: inner.y.saturating_sub(HEADER_ROWS),
        height: 1,
        ..inner
    };
    frame.render_widget(Paragraph::new(line), top);
    rule(
        frame,
        Rect {
            y: top.y + 1,
            ..top
        },
    );
}

fn url_bar(app: &App) -> Option<Line<'static>> {
    let path = app.selected.as_ref()?;
    let def = app.workspace.request(path)?;
    let method = def.method.to_ascii_uppercase();
    let vars = app.vars_for(Some(path));
    let mut spans = vec![
        Span::styled(format!(" {method} "), badge(theme::method(&method))),
        Span::raw("  "),
    ];
    spans.extend(with_placeholders(&def.url, fg(palette().text), Some(&vars)));
    Some(Line::from(spans))
}

fn empty_response(frame: &mut Frame, area: Rect, app: &App, block: Block) {
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let running = app
        .selected
        .as_ref()
        .is_some_and(|path| app.running.contains_key(path));
    let lines = if running {
        vec![Line::from(vec![
            Span::styled(app.spinner().to_string(), bold(palette().yellow)),
            Span::styled("  sending…", fg(palette().subtle)),
        ])]
    } else if app.selected.is_some() {
        vec![
            Line::from(vec![
                key_hint("⏎"),
                Span::styled(" send   ", fg(palette().subtle)),
                key_hint("i"),
                Span::styled(" edit   ", fg(palette().subtle)),
                key_hint("space"),
                Span::styled(" menu   ", fg(palette().subtle)),
                key_hint("?"),
                Span::styled(" keys", fg(palette().subtle)),
            ]),
            Line::default(),
            Line::styled("no response yet", fg(palette().muted)),
        ]
    } else {
        Vec::new()
    };
    let height = lines.len() as u16;
    let [_, middle, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(height),
        Constraint::Fill(1),
    ])
    .areas(inner);
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), middle);
}

fn reader(frame: &mut Frame, area: Rect, inner: Rect, app: &App, focus: Focus) {
    let content = app.content(focus);
    let reader = app.reader(focus);
    let focused = app.focus == focus;
    let search = reader
        .editor
        .search_query()
        .filter(|_| !app.search.query.is_empty())
        .unwrap_or_default();
    let line = |row: usize| {
        if row < content.len() {
            content.line(row)
        } else {
            Line::default()
        }
    };
    buffer::render(
        frame,
        BufferView {
            area,
            inner,
            focused,
            show_cursor: focused
                && app.mode == Mode::Normal
                && app.overlay.is_none()
                && app.keys.pending.is_none(),
            search,
            line: &line,
        },
        &reader.editor,
    );
}

fn summary(app: &App) -> Option<Line<'static>> {
    let output = app.result()?;
    let separator = || Span::styled("  ·  ", fg(palette().border));
    let mut spans = Vec::new();
    match &output.response {
        Some(response) => {
            spans.push(Span::styled(
                format!(" {} {} ", response.status, response.reason),
                badge(theme::status(response.status)),
            ));
            spans.push(Span::raw("  "));
            spans.push(Span::styled(
                format!("{} ms", response.elapsed_ms()),
                bold(palette().text),
            ));
            spans.push(separator());
            spans.push(Span::styled(
                format_size(response.body.len()),
                fg(palette().subtle),
            ));
            if let Some(content_type) = response.content_type() {
                spans.push(separator());
                spans.push(Span::styled(content_type.to_string(), fg(palette().muted)));
            }
        }
        None => spans.push(Span::styled(" FAILED ", badge(palette().red))),
    }
    if !output.tests.is_empty() {
        let failed = output.failed();
        let (mark, color) = if failed == 0 {
            ("✓", palette().green)
        } else {
            ("✗", palette().red)
        };
        spans.push(separator());
        spans.push(Span::styled(
            format!("{mark} {}/{} tests", output.passed(), output.tests.len()),
            bold(color),
        ));
    }
    if output.error.is_some() && output.response.is_some() {
        spans.push(separator());
        spans.push(Span::styled("script error", bold(palette().red)));
    }
    Some(Line::from(spans))
}
