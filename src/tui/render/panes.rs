use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::Frame;

use super::frame::{pane_block, tabs};
use super::viewer::{self, ViewerOptions};
use crate::http::format_size;
use crate::tui::app::App;
use crate::tui::pane::Focus;
use crate::tui::theme::{badge, bold, fg, GREEN, MUTED, RED, SUBTLE, TEXT};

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
            fg(MUTED),
        ));
    }
    let content = app.content(Focus::Request);
    viewer::render(
        frame,
        area,
        block,
        &content,
        &app.request.viewport,
        options(app),
    );
}

pub fn render_response(frame: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == Focus::Response;
    let mut block =
        pane_block("Response", focused).title(tabs(app.response.tab, focused).right_aligned());
    if let Some(summary) = summary(app) {
        block = block.title_bottom(summary);
    }
    let content = app.content(Focus::Response);
    viewer::render(
        frame,
        area,
        block,
        &content,
        &app.response.viewport,
        options(app),
    );
}

fn options(app: &App) -> ViewerOptions<'_> {
    ViewerOptions {
        wrap: app.wrap,
        search: &app.search.query,
    }
}

fn summary(app: &App) -> Option<Line<'static>> {
    let output = app.result()?;
    let mut spans = vec![Span::raw(" ")];
    match &output.response {
        Some(response) => {
            spans.push(Span::styled(
                format!(" {} {} ", response.status, response.reason),
                badge(crate::tui::theme::status(response.status)),
            ));
            spans.push(Span::styled(
                format!("  {} ms", response.elapsed_ms()),
                fg(TEXT),
            ));
            spans.push(Span::styled(
                format!("  {}", format_size(response.body.len())),
                fg(SUBTLE),
            ));
            if let Some(content_type) = response.content_type() {
                spans.push(Span::styled(format!("  {content_type}"), fg(MUTED)));
            }
        }
        None => spans.push(Span::styled(" FAILED ", badge(RED))),
    }
    if !output.tests.is_empty() {
        let failed = output.failed();
        let (mark, color) = if failed == 0 {
            ("✓", GREEN)
        } else {
            ("✗", RED)
        };
        spans.push(Span::styled(
            format!("  {mark} {}/{}", output.passed(), output.tests.len()),
            bold(color),
        ));
    }
    if output.error.is_some() && output.response.is_some() {
        spans.push(Span::styled("  script error", bold(RED)));
    }
    if let Some(at) = output.finished_at {
        spans.push(Span::styled(
            format!("  {}", at.format("%H:%M:%S")),
            fg(MUTED),
        ));
    }
    spans.push(Span::raw(" "));
    Some(Line::from(spans))
}
