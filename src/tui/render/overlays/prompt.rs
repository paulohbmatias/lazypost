use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::icons::Icon;
use crate::tui::mode::Prompt;
use crate::tui::render::frame::popup_block;
use crate::tui::render::layout::sized;
use crate::tui::render::strip::Strip;
use crate::tui::theme::{badge, bold, fg, palette};

const WIDTH: u16 = 64;
const HEIGHT: u16 = 7;

struct Dialog {
    icon: Icon,
    title: &'static str,
    message: String,
    accept: &'static str,
    asks_text: bool,
}

fn dialog(app: &App, prompt: &Prompt) -> Dialog {
    let text = |icon, title, message: &str, accept| Dialog {
        icon,
        title,
        message: message.to_string(),
        accept,
        asks_text: true,
    };
    match prompt {
        Prompt::NewRequest => text(
            Icon::Add,
            "New request",
            "Path of the file, like users/create",
            "Create",
        ),
        Prompt::NewFolder => text(
            Icon::AddFolder,
            "New folder",
            "Path of the folder, like users",
            "Create",
        ),
        Prompt::Rename(path) => text(
            Icon::Edit,
            "Rename",
            &format!("New name for {}", app.workspace.relative(path)),
            "Rename",
        ),
        Prompt::Move(path) => text(
            Icon::Move,
            "Move",
            &format!("New path for {}", app.workspace.relative(path)),
            "Move",
        ),
        Prompt::SaveResponse => text(
            Icon::Save,
            "Save response",
            "File to write the body to, like users.json",
            "Save",
        ),
        Prompt::Message(path) => text(
            Icon::Send,
            "Send a message",
            &format!("To {}, <Esc> goes back", app.workspace.request_name(path)),
            "Send",
        ),
        Prompt::ConfirmDelete(path) => {
            let relative = app.workspace.relative(path);
            let message = if path.is_dir() {
                let count = app.workspace.requests_under(path).len();
                format!("Delete {relative}/ with everything in it ({count} requests)?")
            } else {
                format!("Delete {relative}?")
            };
            Dialog {
                icon: Icon::Delete,
                title: "Delete",
                message,
                accept: "Delete",
                asks_text: false,
            }
        }
    }
}

fn tail(text: &str, cursor: usize, width: usize) -> (String, usize) {
    let mut hidden = 0;
    let mut skipped = 0;
    for c in text.chars() {
        if cursor - hidden < width {
            break;
        }
        hidden += c.to_string().width();
        skipped += 1;
    }
    (text.chars().skip(skipped).collect(), cursor - hidden)
}

pub fn render(frame: &mut Frame, area: Rect, app: &App, prompt: &Prompt) {
    let dialog = dialog(app, prompt);
    let popup = sized(area, WIDTH, HEIGHT);
    frame.render_widget(Clear, popup);
    app.hits.add(popup, Target::Popup);
    let block = popup_block(&dialog.icon.label(dialog.title));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let row = |offset: u16| Rect {
        y: (inner.y + offset).min(inner.bottom().saturating_sub(1)),
        height: 1,
        ..inner
    };
    frame.render_widget(
        Paragraph::new(Span::styled(dialog.message, fg(palette().subtle))),
        row(0),
    );
    if dialog.asks_text {
        let field = row(2);
        let width = usize::from(field.width).saturating_sub(3);
        let (text, cursor) = tail(app.line.text(), app.line.cursor_column().into(), width);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw(" "),
                Span::styled(text, fg(palette().text)),
            ]))
            .style(Style::new().bg(palette().surface)),
            field,
        );
        let caret = Position::new(field.x + 1 + cursor as u16, field.y);
        app.assist.anchor(Some(caret));
        frame.set_cursor_position(caret);
    }
    let (color, accept_key, dismiss_key) = if dialog.asks_text {
        (palette().accent, "⏎", "esc")
    } else {
        (palette().red, "y", "n")
    };
    let mut buttons = Strip::default();
    buttons
        .target(
            Target::Dismiss,
            vec![Span::styled(
                format!("  Cancel ({dismiss_key})  "),
                bold(palette().text).bg(palette().surface),
            )],
        )
        .push(Span::raw(" "))
        .target(
            Target::Accept,
            vec![Span::styled(
                format!("  {} ({accept_key})  ", dialog.accept),
                badge(color),
            )],
        );
    buttons.render_right(frame, app, row(4));
}
