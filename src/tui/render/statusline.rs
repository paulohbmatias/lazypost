use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use super::strip::Strip;
use crate::tui::actions::Action;
use crate::tui::app::App;
use crate::tui::editor::EditorMode;
use crate::tui::hits::Target;
use crate::tui::icons::Icon;
use crate::tui::mode::{Mode, NoticeLevel, Overlay};
use crate::tui::pane::Focus;
use crate::tui::theme::{badge, bold, fg, palette};

pub fn render_status(frame: &mut Frame, area: Rect, app: &App) {
    frame.render_widget(Block::new().style(Style::new().bg(palette().mantle)), area);
    let (label, color) = mode_badge(app);
    let segment = Style::new().bg(palette().surface);
    let mut left = vec![
        Span::styled(format!(" {label} "), badge(color)),
        Span::raw("  "),
        Span::styled(app.workspace.name(), fg(palette().subtle)),
    ];
    if let Some(path) = &app.selected {
        let relative = app.workspace.relative(path);
        let parts: Vec<&str> = relative.split(['/', '\\']).collect();
        for (index, part) in parts.iter().enumerate() {
            left.push(Span::styled(" › ", fg(palette().muted)));
            let style = if index + 1 == parts.len() {
                bold(palette().text)
            } else {
                fg(palette().subtle)
            };
            left.push(Span::styled(part.to_string(), style));
        }
    }
    frame.render_widget(Paragraph::new(Line::from(left)), area);

    let mut strip = Strip::default();
    let mut right = Vec::new();
    let mut keys = app.keys.display();
    if app.reader_has_focus() {
        keys.push_str(&app.reader(app.focus).editor.pending_keys());
    }
    if let Some(editor) = app.editor.as_ref().filter(|_| app.focus == Focus::Request) {
        keys.push_str(&editor.pending_keys());
        if let Some(name) = editor.recording_macro() {
            right.push(Span::styled(
                format!("recording @{name}  "),
                bold(palette().red),
            ));
        }
        if editor.is_modified() {
            right.push(Span::styled("● unsaved  ", bold(palette().yellow)));
        }
    }
    if !keys.is_empty() {
        right.push(Span::styled(format!("{keys}  "), bold(palette().yellow)));
    }
    if !app.search.query.is_empty() {
        right.push(Span::styled(
            format!("/{}  ", app.search.query),
            fg(palette().yellow),
        ));
    }
    if !app.running.is_empty() {
        right.push(Span::styled(
            format!("{} {}  ", app.spinner(), app.running.len()),
            fg(palette().yellow),
        ));
    }
    if let Some(runner) = app.runner.as_ref().filter(|r| r.is_running()) {
        let done = runner.reports().count();
        right.push(Span::styled(
            format!("{} run {done}/{}  ", app.spinner(), runner.items.len()),
            fg(palette().cyan),
        ));
    }
    if app.wrap {
        right.push(Span::styled("wrap  ", fg(palette().muted)));
    }
    strip
        .extend(right)
        .target(
            Target::Perform(Action::ShowVariables),
            vec![Span::styled(
                format!(" {} vars ", app.state.variable_count(app.env_name())),
                segment.fg(palette().subtle),
            )],
        )
        .target(
            Target::Perform(Action::Help),
            vec![Span::styled(
                format!(" {} help ", app.help_key()),
                badge(color),
            )],
        );
    strip.render_right(frame, app, area);
}

fn mode_badge(app: &App) -> (&'static str, ratatui::style::Color) {
    if let (Mode::Normal, None, Some(mode)) = (&app.mode, &app.overlay, app.editor_mode()) {
        let color = match mode {
            EditorMode::Normal => palette().accent,
            EditorMode::Insert => palette().green,
            EditorMode::Visual { .. } => palette().magenta,
        };
        return (mode.label(), color);
    }
    match (&app.mode, &app.overlay) {
        (Mode::Command, _) => ("COMMAND", palette().yellow),
        (Mode::Search, _) => ("SEARCH", palette().yellow),
        (Mode::Prompt(_), _) => ("INPUT", palette().green),
        (Mode::Normal, Some(Overlay::Picker(_))) => ("PICKER", palette().magenta),
        (Mode::Normal, Some(_)) => ("VIEW", palette().cyan),
        (Mode::Normal, None) => ("NORMAL", palette().accent),
    }
}

pub fn render_command_line(frame: &mut Frame, area: Rect, app: &App) {
    let prefix = match &app.mode {
        Mode::Command => ":",
        Mode::Search if app.search.editor_forward == Some(false) => "?",
        Mode::Search => "/",
        Mode::Prompt(_) | Mode::Normal => {
            return frame.render_widget(Paragraph::new(notice_line(app)), area)
        }
    };
    let line = Line::from(vec![
        Span::styled(prefix, fg(palette().yellow)),
        Span::styled(app.line.text().to_string(), fg(palette().text)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
    let x = area.x + 1 + app.line.cursor_column();
    let caret = Position::new(x.min(area.right().saturating_sub(1)), area.y);
    app.assist.anchor(Some(caret));
    frame.set_cursor_position(caret);
}

fn notice_line(app: &App) -> Line<'static> {
    match &app.notice {
        Some(notice) if notice.level == NoticeLevel::Error => Line::from(vec![
            Span::styled(format!("{} ", Icon::Fail.glyph()), bold(palette().red)),
            Span::styled(notice.text.clone(), fg(palette().red)),
        ]),
        Some(notice) => Line::from(vec![
            Span::styled(format!("{} ", Icon::Info.glyph()), fg(palette().accent)),
            Span::styled(notice.text.clone(), fg(palette().text)),
        ]),
        None => hints(app),
    }
}

fn hints(app: &App) -> Line<'static> {
    let pairs: &[(&str, &str)] = if app.assist.popup().is_some() {
        &[
            ("tab ⏎", "accept"),
            ("<C-n> <C-p>", "choose"),
            ("<C-e>", "close"),
        ]
    } else if app.editor_has_focus() {
        &[
            ("<C-s>", "save"),
            (":q", "close"),
            ("<C-h>", "explorer"),
            ("space r", "send"),
        ]
    } else if app.reader_has_focus() {
        &[
            ("⏎", "send"),
            ("v y", "copy"),
            ("s", "jump"),
            ("K", "full value"),
            ("za", "fold"),
            ("space w", "wrap"),
            ("i", "edit"),
            ("space ?", "help"),
        ]
    } else {
        &[
            ("⏎", "send"),
            ("i", "edit"),
            ("space m", "menu"),
            ("space space", "find"),
            ("/", "search"),
            ("?", "help"),
        ]
    };
    let mut spans = Vec::new();
    for (key, description) in pairs {
        spans.push(Span::styled(key.to_string(), bold(palette().accent)));
        spans.push(Span::styled(
            format!(" {description}   "),
            fg(palette().muted),
        ));
    }
    Line::from(spans)
}
