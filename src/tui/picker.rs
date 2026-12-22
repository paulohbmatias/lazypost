use super::input::LineInput;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerKind {
    Request,
    Environment,
    Theme,
    Workspace,
    Icons,
    History,
    Compare,
    Language,
}

#[derive(Debug, Clone)]
pub struct PickerItem {
    pub badge: Option<String>,
    pub label: String,
    pub detail: String,
    pub value: String,
}

#[derive(Debug)]
pub struct Picker {
    pub kind: PickerKind,
    pub title: &'static str,
    pub items: Vec<PickerItem>,
    pub query: LineInput,
    pub matches: Vec<usize>,
    pub cursor: usize,
}

impl Picker {
    pub fn new(kind: PickerKind, title: &'static str, items: Vec<PickerItem>) -> Picker {
        let mut picker = Picker {
            kind,
            title,
            matches: Vec::new(),
            items,
            query: LineInput::default(),
            cursor: 0,
        };
        picker.refilter();
        picker
    }

    pub fn refilter(&mut self) {
        let query = self.query.text().to_string();
        self.cursor = 0;
        if query.trim().is_empty() {
            self.matches = (0..self.items.len()).collect();
            return;
        }
        let mut scored: Vec<(i64, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                fuzzy_score(&format!("{} {}", item.label, item.detail), &query)
                    .map(|score| (score, index))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        self.matches = scored.into_iter().map(|(_, index)| index).collect();
        self.cursor = 0;
    }

    pub fn move_by(&mut self, delta: isize) {
        if self.matches.is_empty() {
            return;
        }
        let len = self.matches.len() as isize;
        self.cursor = (self.cursor as isize + delta).rem_euclid(len) as usize;
    }

    pub fn selected(&self) -> Option<&PickerItem> {
        self.matches
            .get(self.cursor)
            .map(|index| &self.items[*index])
    }
}

pub fn fuzzy_score(haystack: &str, needle: &str) -> Option<i64> {
    let hay: Vec<char> = haystack.to_lowercase().chars().collect();
    let mut score = 0_i64;
    let mut position = 0;
    let mut previous: Option<usize> = None;
    for wanted in needle.to_lowercase().chars().filter(|c| !c.is_whitespace()) {
        let found = (position..hay.len()).find(|&i| hay[i] == wanted)?;
        score += 1;
        if previous.is_some_and(|p| p + 1 == found) {
            score += 8;
        }
        if found == 0 || matches!(hay[found - 1], '/' | ' ' | '-' | '_' | '.') {
            score += 4;
        }
        previous = Some(found);
        position = found + 1;
    }
    Some(score * 1000 - hay.len() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_prefers_contiguous_and_word_starts() {
        assert!(fuzzy_score("auth/login.yaml", "xyz").is_none());
        let contiguous = fuzzy_score("auth/login.yaml", "login").unwrap();
        let scattered = fuzzy_score("a long item name", "login").unwrap();
        assert!(contiguous > scattered);
        assert!(fuzzy_score("anything", "").is_some());
    }
}
