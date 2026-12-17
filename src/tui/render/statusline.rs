use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::editor::EditorMode;
use crate::tui::mode::{Mode, NoticeLevel, Overlay, Prompt};
use crate::tui::pane::Focus;
use crate::tui::theme::{
    badge, fg, BLUE, CYAN, GREEN, MAGENTA, MUTED, RED, SUBTLE, SURFACE, TEXT, YELLOW,
};

pub fn render_status(frame: &mut Frame, area: Rect, app: &App) {
    let (label, color) = mode_badge(app);
    let env = app.env_name().unwrap_or("no env");
    let mut left = vec![
        Span::styled(format!(" {label} "), badge(color)),
        Span::styled(format!("  {env} "), fg(MAGENTA).bg(SURFACE)),
        Span::styled(format!(" {} ", app.workspace.name()), fg(SUBTLE)),
    ];
    if let Some(path) = &app.selected {
        left.push(Span::styled(app.workspace.relative(path), fg(TEXT)));
    }
    frame.render_widget(Paragraph::new(Line::from(left)), area);

    let mut right = Vec::new();
    let mut keys = app.keys.display();
    if let Some(editor) = app.editor.as_ref().filter(|_| app.focus == Focus::Request) {
        keys.push_str(&editor.pending_keys());
        if editor.is_modified() {
            right.push(Span::styled("[+]  ", fg(YELLOW)));
        }
    }
    if !keys.is_empty() {
        right.push(Span::styled(format!("{keys}  "), fg(YELLOW)));
    }
    if !app.search.query.is_empty() {
        right.push(Span::styled(format!("/{}  ", app.search.query), fg(YELLOW)));
    }
    if !app.running.is_empty() {
        right.push(Span::styled(
            format!("{} {}  ", app.spinner(), app.running.len()),
            fg(YELLOW),
        ));
    }
    if let Some(runner) = app.runner.as_ref().filter(|r| r.is_running()) {
        let done = runner.reports().count();
        right.push(Span::styled(
            format!("{} run {done}/{}  ", app.spinner(), runner.items.len()),
            fg(CYAN),
        ));
    }
    if app.wrap {
        right.push(Span::styled("wrap  ", fg(MUTED)));
    }
    right.push(Span::styled(
        format!(" {} vars ", app.state.vars.len()),
        fg(SUBTLE).bg(SURFACE),
    ));
    right.push(Span::styled(" ? help ", badge(color)));
    frame.render_widget(Paragraph::new(Line::from(right).right_aligned()), area);
}

fn mode_badge(app: &App) -> (&'static str, ratatui::style::Color) {
    if let (Mode::Normal, None, Some(mode)) = (&app.mode, &app.overlay, app.editor_mode()) {
        let color = match mode {
            EditorMode::Normal => BLUE,
            EditorMode::Insert => GREEN,
            EditorMode::Visual { .. } => MAGENTA,
        };
        return (mode.label(), color);
    }
    match (&app.mode, &app.overlay) {
        (Mode::Command, _) => ("COMMAND", YELLOW),
        (Mode::Search, _) => ("SEARCH", YELLOW),
        (Mode::Prompt(_), _) => ("INPUT", GREEN),
        (Mode::Normal, Some(Overlay::Picker(_))) => ("PICKER", MAGENTA),
        (Mode::Normal, Some(_)) => ("VIEW", CYAN),
        (Mode::Normal, None) => ("NORMAL", BLUE),
    }
}

pub fn render_command_line(frame: &mut Frame, area: Rect, app: &App) {
    let (prefix, show_input) = match &app.mode {
        Mode::Command => (":".to_string(), true),
        Mode::Search => ("/".to_string(), true),
        Mode::Prompt(Prompt::NewRequest) => ("new request (path): ".to_string(), true),
        Mode::Prompt(Prompt::ConfirmDelete(path)) => (
            format!("delete {}? (y/N)", app.workspace.relative(path)),
            false,
        ),
        Mode::Normal => {
            if let Some(notice) = &app.notice {
                let color = if notice.level == NoticeLevel::Error {
                    RED
                } else {
                    TEXT
                };
                frame.render_widget(
                    Paragraph::new(Span::styled(notice.text.clone(), fg(color))),
                    area,
                );
            }
            return;
        }
    };
    let mut spans = vec![Span::styled(prefix.clone(), fg(YELLOW))];
    if show_input {
        spans.push(Span::styled(app.line.text().to_string(), fg(TEXT)));
        let x = area.x + prefix.chars().count() as u16 + app.line.cursor_column();
        frame.set_cursor_position(Position::new(x.min(area.right().saturating_sub(1)), area.y));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}
