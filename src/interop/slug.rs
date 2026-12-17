use std::collections::HashSet;

const MAX_LENGTH: usize = 60;

pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars().flat_map(char::to_lowercase) {
        let ch = fold(ch);
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug: String = slug
        .trim_end_matches('-')
        .chars()
        .take(MAX_LENGTH)
        .collect();
    let slug = slug.trim_end_matches('-').to_string();
    if slug.is_empty() {
        "untitled".to_string()
    } else {
        slug
    }
}

fn fold(ch: char) -> char {
    match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

pub struct Numbering {
    width: usize,
    used: HashSet<String>,
}

impl Numbering {
    pub fn new(count: usize) -> Numbering {
        Numbering {
            width: count.to_string().len().max(2),
            used: HashSet::new(),
        }
    }

    pub fn name(&mut self, index: usize, title: &str) -> String {
        let base = format!(
            "{:0width$}-{}",
            index + 1,
            slugify(title),
            width = self.width
        );
        let mut candidate = base.clone();
        let mut suffix = 2;
        while !self.used.insert(candidate.clone()) {
            candidate = format!("{base}-{suffix}");
            suffix += 1;
        }
        candidate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_ascii_and_numbered() {
        assert_eq!(slugify("Criar usuário / Admin!"), "criar-usuario-admin");
        assert_eq!(slugify("***"), "untitled");
        let mut numbering = Numbering::new(12);
        assert_eq!(numbering.name(0, "Login"), "01-login");
        assert_eq!(numbering.name(0, "Login"), "01-login-2");
    }
}
