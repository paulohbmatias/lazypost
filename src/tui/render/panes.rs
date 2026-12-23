use std::path::Path;

use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph};
use ratatui::Frame;

use super::buffer::{self, BufferView};
use super::frame::{key_hint, pane_block, rule, sections};
use super::strip::Strip;
use crate::http::format_size;
use crate::tui::actions::Action;
use crate::tui::app::App;
use crate::tui::highlight::with_placeholders;
use crate::tui::hits::{Surface, Target};
use crate::tui::icons::Icon;
use crate::tui::mode::Mode;
use crate::tui::pane::Focus;
use crate::tui::theme::{self, badge, bold, fg, palette};
use crate::workspace::RequestDef;

const HEADER_ROWS: u16 = 2;

pub fn render_request(frame: &mut Frame, area: Rect, app: &App) {
    if let Some(editor) = &app.editor {
        return super::editor::render(frame, area, app, editor);
    }
    let focused = app.focus == Focus::Request;
    let mut block = pane_block(&Icon::Request.label("Request"), focused);
    if let Some(path) = &app.selected {
        block = block.title_bottom(Line::styled(
            format!(" {} ", app.workspace.relative(path)),
            fg(palette().muted),
        ));
    }
    let address = app
        .selected
        .as_ref()
        .and_then(|path| Some((path, app.workspace.request(path)?)));
    if address.is_some() {
        block = block.padding(Padding::new(1, 1, HEADER_ROWS, 0));
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    app.hits.add(area, Target::Pane(Focus::Request));
    reader(frame, area, inner, app, Focus::Request);
    if let Some((path, def)) = address {
        let running = app.running.contains_key(path);
        header(
            frame,
            app,
            inner,
            url_bar(app, path, def),
            send_button(running),
        );
    }
    sections(
        frame,
        app,
        area,
        app.request.tab,
        focused,
        Target::RequestSection,
    );
}

pub fn render_response(frame: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == Focus::Response;
    let mut block = pane_block(&Icon::Response.label("Response"), focused);
    app.hits.add(area, Target::Pane(Focus::Response));
    let Some(summary) = summary(app) else {
        empty_response(frame, area, app, block);
        return response_sections(frame, area, app, focused);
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
    let mut buttons = Strip::default();
    buttons
        .icon_button(Icon::Copy, Action::CopyContent)
        .icon_button(Icon::Save, Action::SaveResponse)
        .icon_button(Icon::Wrap, Action::ToggleWrap)
        .icon_button(Icon::Menu, Action::ContextMenu);
    header(frame, app, inner, summary, buttons);
    response_sections(frame, area, app, focused);
}

fn response_sections(frame: &mut Frame, area: Rect, app: &App, focused: bool) {
    sections(
        frame,
        app,
        area,
        app.response.tab,
        focused,
        Target::ResponseSection,
    );
}

fn send_button(running: bool) -> Strip {
    let (icon, text, action, color) = if running {
        (Icon::Stop, "Cancel", Action::Cancel, palette().red)
    } else {
        (Icon::Send, "Send", Action::Run, palette().accent)
    };
    let mut strip = Strip::default();
    strip.push(Span::raw(" ")).target(
        Target::Perform(action),
        vec![Span::styled(
            format!("  {}  ", icon.label(text)),
            badge(color),
        )],
    );
    strip
}

fn header(frame: &mut Frame, app: &App, inner: Rect, line: Line<'static>, buttons: Strip) {
    let top = Rect {
        y: inner.y.saturating_sub(HEADER_ROWS),
        height: 1,
        ..inner
    };
    let buttons_width = buttons.width().min(top.width);
    frame.render_widget(
        Paragraph::new(line),
        Rect {
            width: top.width - buttons_width,
            ..top
        },
    );
    buttons.render_right(frame, app, top);
    rule(
        frame,
        Rect {
            y: top.y + 1,
            ..top
        },
    );
}

fn url_bar(app: &App, path: &Path, def: &RequestDef) -> Line<'static> {
    let method = def.verb();
    let vars = app.vars_for(Some(path));
    let mut spans = vec![
        Span::styled(format!(" {method} "), badge(theme::method(&method))),
        Span::raw("  "),
    ];
    spans.extend(with_placeholders(&def.url, fg(palette().text), Some(&vars)));
    Line::from(spans)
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
                key_hint("space m"),
                Span::styled(" menu   ", fg(palette().subtle)),
                key_hint(app.help_key()),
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
    let text = buffer::render(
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
    )
    .text;
    app.hits.add(text, Target::Text(Surface::Pane(focus)));
}

fn summary(app: &App) -> Option<Line<'static>> {
    let output = app.result()?;
    let separator = || Span::styled("  ·  ", fg(palette().border));
    let mut spans = Vec::new();
    if app.selected.as_ref().is_some_and(|path| app.is_live(path)) {
        spans.push(Span::styled(" LIVE ", badge(palette().yellow)));
        spans.push(Span::raw(" "));
    }
    match &output.response {
        Some(response) => {
            spans.push(Span::styled(
                format!(" {} {} ", response.status, response.reason),
                badge(theme::status(response.status)),
            ));
            spans.push(Span::raw("  "));
            spans.push(Span::styled(
                Icon::Clock.label(&format!("{} ms", response.elapsed_ms())),
                bold(palette().text),
            ));
            spans.push(separator());
            if response.is_stream() {
                let count = response.messages.len();
                spans.push(Span::styled(
                    format!("{count} messages"),
                    fg(palette().subtle),
                ));
                spans.push(separator());
            }
            spans.push(Span::styled(
                Icon::Size.label(&format_size(response.body.len())),
                fg(palette().subtle),
            ));
        }
        None => spans.push(Span::styled(" FAILED ", badge(palette().red))),
    }
    if !output.tests.is_empty() {
        let failed = output.failed();
        let (mark, color) = if failed == 0 {
            (Icon::Ok.glyph(), palette().green)
        } else {
            (Icon::Fail.glyph(), palette().red)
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
    let content_type = output
        .response
        .as_ref()
        .and_then(|response| response.content_type());
    if let Some(content_type) = content_type {
        spans.push(separator());
        spans.push(Span::styled(content_type.to_string(), fg(palette().muted)));
    }
    Some(Line::from(spans))
}
