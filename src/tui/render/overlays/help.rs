use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;

use crate::tui::actions::COMMANDS;
use crate::tui::input::keymap::{prefix_label, ALL};
use crate::tui::render::frame::{popup_block, scrollbar};
use crate::tui::render::layout::centered;
use crate::tui::theme::{bold, fg, CYAN, MAGENTA, MUTED, TEXT};

const SCRIPT_API: &[(&str, &str)] = &[
    (
        "request",
        "pre script: method, url, query, headers, body (all editable)",
    ),
    (
        "response",
        "post script: status, reason, headers, body, json, time, size, url",
    ),
    ("get(name) / has(name)", "read a variable"),
    ("set(name, value) / unset(name)", "write a runtime variable"),
    ("test(name, bool | || {...})", "record a test"),
    (
        "assert(cond, msg) / assert_eq(a, b)",
        "fail the current test",
    ),
    ("log(value) / print(value)", "write to the console tab"),
    ("json(text) / to_json(value)", "parse and serialize JSON"),
    ("uuid() now() now_iso() rand_int(a, b)", "generators"),
    ("base64(s) unbase64(s) url_encode(s) env(name)", "helpers"),
];

pub fn render(frame: &mut Frame, area: Rect, scroll: usize) {
    let popup = centered(area, 78, 86);
    frame.render_widget(Clear, popup);
    let lines = lines();
    let visible = usize::from(popup.height.saturating_sub(2));
    let top = scroll.min(lines.len().saturating_sub(visible));
    let block = popup_block("Help").title_bottom(Line::styled(" j/k scroll · q close ", fg(MUTED)));
    frame.render_widget(
        Paragraph::new(lines.clone())
            .block(block)
            .scroll((top as u16, 0)),
        popup,
    );
    scrollbar(frame, popup, lines.len(), top, visible);
}

fn lines() -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for keymap in ALL {
        let title = match keymap.prefix {
            Some(prefix) => format!("{} ({} …)", keymap.title, prefix_label(prefix)),
            None => keymap.title.to_string(),
        };
        lines.push(Line::styled(title, bold(MAGENTA)));
        for binding in keymap.bindings {
            lines.push(entry(&binding.label(), binding.description));
        }
        lines.push(Line::default());
    }
    lines.push(Line::styled("Counts", bold(MAGENTA)));
    lines.push(entry(
        "5j  3n  2gt",
        "prefix a motion with a number to repeat it",
    ));
    lines.push(Line::default());
    lines.push(Line::styled("Commands", bold(MAGENTA)));
    lines.extend(
        COMMANDS
            .iter()
            .map(|(usage, description)| entry(usage, description)),
    );
    lines.push(Line::default());
    lines.push(Line::styled("Scripts (Rhai)", bold(MAGENTA)));
    lines.extend(
        SCRIPT_API
            .iter()
            .map(|(usage, description)| entry(usage, description)),
    );
    lines
}

fn entry(keys: &str, description: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {keys:<38}"), fg(CYAN)),
        Span::styled(description.to_string(), fg(TEXT)),
    ])
}
