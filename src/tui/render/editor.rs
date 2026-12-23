use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::Frame;

use super::buffer::{self, BufferView};
use super::frame::pane_block;
use super::strip::Strip;
use crate::tui::actions::Action;
use crate::tui::app::App;
use crate::tui::editor::Editor;
use crate::tui::highlight::yaml_document;
use crate::tui::hits::{Surface, Target};
use crate::tui::icons::Icon;
use crate::tui::mode::Mode;
use crate::tui::pane::Focus;
use crate::tui::theme::{fg, palette};

fn status_title(editor: &Editor) -> Line<'static> {
    match editor.diagnostic() {
        Ok(()) => Line::styled(" ✓ valid ", fg(palette().green)),
        Err(error) => {
            let first = error.lines().next().unwrap_or_default().to_string();
            Line::styled(format!(" ✗ {first} "), fg(palette().red))
        }
    }
}

pub fn render(frame: &mut Frame, area: Rect, app: &App, editor: &Editor) {
    let focused = app.focus == Focus::Request;
    let modified = if editor.is_modified() { " [+]" } else { "" };
    let title = format!("Edit {}{modified}", app.workspace.relative(editor.path()));
    let block = pane_block(&title, focused).title_bottom(status_title(editor));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    app.hits.add(area, Target::Pane(Focus::Request));
    let mut strip = Strip::default();
    strip
        .icon_button(Icon::Send, Action::Run)
        .icon_button(Icon::Menu, Action::ContextMenu);
    let border = Rect {
        x: area.x + 1,
        width: area.width.saturating_sub(2),
        height: 1,
        ..area
    };
    strip.render_right(frame, app, border);

    let vars = app
        .workspace
        .requests
        .contains_key(editor.path())
        .then(|| app.vars_for(Some(editor.path())));
    let highlighted = yaml_document(&editor.text(), vars.as_ref());
    let search = editor
        .search_query()
        .filter(|_| !app.search.query.is_empty())
        .unwrap_or_default();
    let line = |row: usize| highlighted.get(row).cloned().unwrap_or_default();
    let drawn = buffer::render(
        frame,
        BufferView {
            area,
            inner,
            focused,
            show_cursor: focused && app.mode == Mode::Normal && app.overlay.is_none(),
            search,
            line: &line,
        },
        editor,
    );
    app.assist.anchor(drawn.caret);
    app.hits
        .add(drawn.text, Target::Text(Surface::Pane(Focus::Request)));
}
