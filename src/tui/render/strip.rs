use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use crate::tui::actions::Action;
use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::icons::Icon;
use crate::tui::theme::{bold, fg, palette};

struct Piece {
    spans: Vec<Span<'static>>,
    target: Option<Target>,
}

impl Piece {
    fn width(&self) -> u16 {
        self.spans
            .iter()
            .map(|span| span.content.width() as u16)
            .sum()
    }
}

#[derive(Default)]
pub struct Strip {
    pieces: Vec<Piece>,
}

impl Strip {
    pub fn push(&mut self, span: Span<'static>) -> &mut Strip {
        self.extend(vec![span])
    }

    pub fn extend(&mut self, spans: Vec<Span<'static>>) -> &mut Strip {
        self.pieces.push(Piece {
            spans,
            target: None,
        });
        self
    }

    pub fn target(&mut self, target: Target, spans: Vec<Span<'static>>) -> &mut Strip {
        self.pieces.push(Piece {
            spans,
            target: Some(target),
        });
        self
    }

    pub fn icon_button(&mut self, icon: Icon, action: Action) -> &mut Strip {
        self.target(
            Target::Perform(action),
            vec![Span::styled(
                format!(" {} ", icon.glyph()),
                fg(palette().subtle),
            )],
        )
    }

    pub fn button(&mut self, icon: Icon, text: &str, action: Action) -> &mut Strip {
        self.target(
            Target::Perform(action),
            vec![Span::styled(
                format!(" {} ", icon.label(text)),
                bold(palette().text).bg(palette().surface),
            )],
        )
    }

    pub fn width(&self) -> u16 {
        self.pieces.iter().map(Piece::width).sum()
    }

    pub fn render(self, frame: &mut Frame, app: &App, area: Rect) {
        let mut x = area.x;
        for piece in self.pieces {
            let width = piece.width().min(area.right().saturating_sub(x));
            if width == 0 {
                continue;
            }
            let rect = Rect::new(x, area.y, width, 1);
            let mut line = Line::from(piece.spans);
            if let Some(target) = piece.target {
                app.hits.add(rect, target);
                if app.overlay.is_none() && app.hits.hovers(rect) {
                    for span in &mut line.spans {
                        span.style = span
                            .style
                            .bg(palette().border)
                            .fg(palette().text)
                            .add_modifier(Modifier::BOLD);
                    }
                }
            }
            frame.render_widget(line, rect);
            x += width;
        }
    }

    pub fn render_right(self, frame: &mut Frame, app: &App, area: Rect) {
        let width = self.width().min(area.width);
        let area = Rect {
            x: area.right() - width,
            width,
            ..area
        };
        self.render(frame, app, area);
    }
}
