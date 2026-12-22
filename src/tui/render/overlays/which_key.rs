use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;

use crate::tui::actions::Action;
use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::icons::Icon;
use crate::tui::input::keymap::{prefix_keymap, prefix_label};
use crate::tui::render::frame::popup_block;
use crate::tui::theme::{bold, fg, palette};

pub fn render(frame: &mut Frame, area: Rect, app: &App, prefix: char) {
    let Some(keymap) = prefix_keymap(prefix) else {
        return;
    };
    let lines: Vec<Line> = keymap
        .bindings
        .iter()
        .map(|binding| {
            let is_group = matches!(binding.action, Action::Prefix(_));
            Line::from(vec![
                Span::styled(format!(" {:>5} ", binding.label()), bold(palette().cyan)),
                Span::styled(
                    format!("{:<2}", binding.action.icon().map_or("", Icon::glyph)),
                    fg(palette().accent),
                ),
                Span::styled(
                    binding.description,
                    fg(if is_group {
                        palette().magenta
                    } else {
                        palette().text
                    }),
                ),
            ])
        })
        .collect();
    let width = 48.min(area.width);
    let height = (lines.len() as u16 + 2).min(area.height);
    let popup = Rect {
        x: area.right().saturating_sub(width + 1),
        y: area.bottom().saturating_sub(height + 2),
        width,
        height,
    };
    frame.render_widget(Clear, popup);
    let title = format!("{} {}", prefix_label(prefix), keymap.title.to_lowercase());
    let block = popup_block(&title);
    let inner = block.inner(popup);
    frame.render_widget(Paragraph::new(lines).block(block), popup);
    app.hits.add(popup, Target::Popup);
    for (row, binding) in inner.rows().zip(keymap.bindings) {
        app.hits.add(row, Target::Perform(binding.action));
    }
}
