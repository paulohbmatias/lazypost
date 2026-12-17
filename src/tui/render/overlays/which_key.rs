use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;

use crate::tui::actions::Action;
use crate::tui::input::keymap::{prefix_keymap, prefix_label};
use crate::tui::render::frame::popup_block;
use crate::tui::theme::{bold, fg, palette};

pub fn render(frame: &mut Frame, area: Rect, prefix: char) {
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
                Span::styled("➜ ", fg(palette().muted)),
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
    let width = 44.min(area.width);
    let height = (lines.len() as u16 + 2).min(area.height);
    let popup = Rect {
        x: area.right().saturating_sub(width + 1),
        y: area.bottom().saturating_sub(height + 2),
        width,
        height,
    };
    frame.render_widget(Clear, popup);
    let title = format!("{} {}", prefix_label(prefix), keymap.title.to_lowercase());
    frame.render_widget(Paragraph::new(lines).block(popup_block(&title)), popup);
}
