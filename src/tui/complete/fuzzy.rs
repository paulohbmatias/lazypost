const PREFIX: i64 = 4000;
const WORD: i64 = 3000;
const INSIDE: i64 = 2000;
const SCATTERED: i64 = 1000;
const SHORTEST_INSIDE: usize = 2;
const SHORTEST_SCATTERED: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Match {
    pub score: i64,
    pub columns: Vec<usize>,
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn starts_word(chars: &[char], index: usize) -> bool {
    index == 0
        || !chars[index - 1].is_alphanumeric()
        || (chars[index].is_uppercase() && chars[index - 1].is_lowercase())
}

fn contiguous(chars: &[char], folded: &[char], wanted: &[char]) -> Option<Match> {
    let mut inside = None;
    for start in 0..=folded.len().checked_sub(wanted.len())? {
        if folded[start..start + wanted.len()] != *wanted {
            continue;
        }
        let found = |base: i64| Match {
            score: base - (start * 4 + folded.len()) as i64,
            columns: (start..start + wanted.len()).collect(),
        };
        if start == 0 {
            return Some(found(PREFIX));
        }
        if starts_word(chars, start) {
            return Some(found(WORD));
        }
        if inside.is_none() && wanted.len() >= SHORTEST_INSIDE {
            inside = Some(found(INSIDE));
        }
    }
    inside
}

fn scattered(chars: &[char], folded: &[char], wanted: &[char]) -> Option<Match> {
    if wanted.len() < SHORTEST_SCATTERED {
        return None;
    }
    let first = (0..folded.len()).find(|&i| folded[i] == wanted[0] && starts_word(chars, i))?;
    let mut columns = vec![first];
    for c in &wanted[1..] {
        let from = columns.last().map_or(0, |last| last + 1);
        let next = (from..folded.len())
            .find(|&i| folded[i] == *c && (i == from || starts_word(chars, i)))
            .or_else(|| (from..folded.len()).find(|&i| folded[i] == *c))?;
        columns.push(next);
    }
    let spread = columns.last().unwrap_or(&first) - first;
    Some(Match {
        score: SCATTERED - (spread * 8 + folded.len()) as i64,
        columns,
    })
}

pub fn matched(label: &str, query: &str) -> Option<Match> {
    let wanted: Vec<char> = query.chars().map(lower).collect();
    if wanted.is_empty() {
        return Some(Match::default());
    }
    let chars: Vec<char> = label.chars().collect();
    let folded: Vec<char> = chars.iter().copied().map(lower).collect();
    contiguous(&chars, &folded, &wanted).or_else(|| scattered(&chars, &folded, &wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_prefixes_then_words_then_the_rest() {
        let score = |label: &str, query: &str| matched(label, query).map(|found| found.score);
        assert!(score("method", "me") > score("Content-Media", "me"));
        assert!(score("Content-Type", "ty") > score("empty", "ty"));
        assert!(score("empty", "ty") > score("the long yard", "tly"));
        assert!(score("GET", "x").is_none());
        assert!(score("empty", "t").is_none());
        assert_eq!(matched("responseTime", "ti").unwrap().columns, [8, 9]);
        assert_eq!(matched("Content-Type", "cty").unwrap().columns, [0, 8, 9]);
    }
}
