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
        "pm.test(name, fn)",
        "record a test, fn may take done or be async",
    ),
    ("pm.expect(value).to...", "chai BDD assertions"),
    (
        "pm.response",
        "code status headers json() text() responseTime",
    ),
    (
        "pm.response.to.have.status(200)",
        "response assertions: header jsonBody jsonSchema",
    ),
    (
        "pm.request",
        "method url headers body, editable in pre scripts",
    ),
    (
        "pm.environment / pm.collectionVariables",
        "get set unset has, saved to state",
    ),
    (
        "pm.variables / pm.globals",
        "local for this run / saved to state",
    ),
    ("pm.sendRequest(req, cb) / await", "send another request"),
    (
        "pm.execution.setNextRequest(name)",
        "jump in the runner, null stops",
    ),
    (
        "pm.execution.skipRequest()",
        "skip sending from a pre script",
    ),
    ("console.log / warn / error", "write to the console tab"),
    ("require(name)", "lodash crypto-js moment uuid chai ajv tv4"),
    ("_ CryptoJS atob btoa tests[]", "Postman sandbox globals"),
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
    lines.push(Line::styled("Scripts (Postman JavaScript)", bold(MAGENTA)));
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
