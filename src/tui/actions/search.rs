use crate::tui::app::App;
use crate::tui::highlight::search_contains;
use crate::tui::mode::Mode;
use crate::tui::pane::Focus;

impl App {
    pub fn start_search(&mut self) {
        self.search.backup = self.search.query.clone();
        self.enter_line_mode(Mode::Search, "");
    }

    pub fn search_jump(&mut self, forward: bool, count: usize, inclusive: bool) {
        let query = self.search.query.clone();
        if query.is_empty() {
            self.notify("no search pattern, press / to search");
            return;
        }
        let (texts, current) = match self.focus {
            Focus::Tree => (
                self.rows().into_iter().map(|r| r.name).collect::<Vec<_>>(),
                self.tree.cursor,
            ),
            focus => {
                let content = self.content(focus);
                let texts = (0..content.len()).map(|i| content.text(i)).collect();
                let top = match focus {
                    Focus::Response => self.response.viewport.top,
                    _ => self.request.viewport.top,
                };
                (texts, top)
            }
        };
        let mut position = current;
        for step in 0..count {
            match next_match(&texts, &query, position, forward, inclusive && step == 0) {
                Some(found) => position = found,
                None => {
                    self.fail(format!("pattern not found: {query}"));
                    return;
                }
            }
        }
        let len = texts.len();
        let wrap = self.wrap;
        match self.focus {
            Focus::Tree => {
                self.tree.move_to(position, len);
                self.sync_selection();
            }
            Focus::Response => self.response.viewport.show_line(position, len, wrap),
            Focus::Request => self.request.viewport.show_line(position, len, wrap),
        }
    }
}

fn next_match(
    texts: &[String],
    query: &str,
    from: usize,
    forward: bool,
    inclusive: bool,
) -> Option<usize> {
    let len = texts.len();
    if len == 0 {
        return None;
    }
    let start = if inclusive { 0 } else { 1 };
    (start..=len).find_map(|offset| {
        let index = if forward {
            (from + offset) % len
        } else {
            (from + len * 2 - offset) % len
        };
        search_contains(&texts[index], query).then_some(index)
    })
}

#[cfg(test)]
mod tests {
    use super::next_match;

    #[test]
    fn wraps_around_in_both_directions() {
        let texts: Vec<String> = ["alpha", "beta", "gamma", "beta"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(next_match(&texts, "beta", 1, true, false), Some(3));
        assert_eq!(next_match(&texts, "beta", 3, true, false), Some(1));
        assert_eq!(next_match(&texts, "beta", 1, false, false), Some(3));
        assert_eq!(next_match(&texts, "BETA", 1, true, true), Some(1));
        assert_eq!(next_match(&texts, "zeta", 0, true, true), None);
    }
}
