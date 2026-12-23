use std::collections::HashMap;
use std::sync::LazyLock;

pub const GLOBAL: &str = "Global";
pub const ANY: &str = "Any";
const SAME_TYPE: &str = "@";
const CARET_MARK: char = '$';

static SECTIONS: LazyLock<HashMap<&'static str, Section>> =
    LazyLock::new(|| parse(include_str!("api.txt")));

#[derive(Debug, Default)]
struct Section {
    parent: Option<&'static str>,
    members: Vec<Member>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: &'static str,
    pub arguments: Option<&'static str>,
    pub returns: &'static str,
    pub snippet: Option<&'static str>,
    pub doc: &'static str,
}

impl Member {
    pub fn argument(&self, index: usize) -> Option<&'static str> {
        self.arguments?
            .split(", ")
            .nth(index)?
            .strip_prefix('"')?
            .strip_suffix('"')
    }

    pub fn signature(&self) -> String {
        match self.arguments {
            Some(arguments) => format!("{}({arguments})", self.name),
            None => self.name.to_string(),
        }
    }

    pub fn insert(&self, caret: char) -> String {
        if let Some(snippet) = self.snippet {
            return snippet
                .replace("\\n", "\n")
                .replacen(CARET_MARK, &caret.to_string(), 1);
        }
        match self.arguments {
            None => self.name.to_string(),
            Some("") => format!("{}()", self.name),
            Some(arguments) if arguments.starts_with('"') => {
                format!("{}(\"{caret}\")", self.name)
            }
            Some(_) => format!("{}({caret})", self.name),
        }
    }
}

fn parse_member(line: &'static str) -> Option<Member> {
    let (code, doc) = line.rsplit_once(" | ")?;
    let (head, snippet) = match code.split_once(" = ") {
        Some((head, snippet)) => (head, Some(snippet)),
        None => (code, None),
    };
    let (signature, returns) = head.rsplit_once(": ")?;
    let (name, arguments) = match signature.split_once('(') {
        Some((name, rest)) => (name, Some(rest.strip_suffix(')')?)),
        None => (signature, None),
    };
    Some(Member {
        name,
        arguments,
        returns,
        snippet,
        doc,
    })
}

fn parse(text: &'static str) -> HashMap<&'static str, Section> {
    let mut sections = HashMap::new();
    for block in text.split("\n\n") {
        let mut lines = block.lines();
        let Some(title) = lines
            .next()
            .and_then(|line| line.strip_prefix('[')?.strip_suffix(']'))
        else {
            continue;
        };
        let (name, parent) = match title.split_once(" < ") {
            Some((name, parent)) => (name, Some(parent)),
            None => (title, None),
        };
        let members = lines.filter_map(parse_member).collect();
        sections.insert(name, Section { parent, members });
    }
    sections
}

pub fn members(section: &str) -> Vec<&'static Member> {
    let mut found: Vec<&'static Member> = Vec::new();
    let mut current = SECTIONS.get(section);
    while let Some(section) = current {
        for member in &section.members {
            if found.iter().all(|known| known.name != member.name) {
                found.push(member);
            }
        }
        current = section.parent.and_then(|parent| SECTIONS.get(parent));
    }
    found
}

pub fn member(section: &str, name: &str) -> Option<&'static Member> {
    members(section)
        .into_iter()
        .find(|member| member.name == name)
}

pub fn returned<'a>(section: &'a str, member: &Member) -> &'a str {
    match member.returns {
        SAME_TYPE => section,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_the_reference_is_read() {
        let text = include_str!("api.txt");
        let lines = text.lines().filter(|line| line.contains(" | ")).count();
        let members: usize = SECTIONS.values().map(|section| section.members.len()).sum();
        assert_eq!(members, lines);
        for section in SECTIONS.values() {
            for member in &section.members {
                let base = member.returns.split('<').next().unwrap_or_default();
                let special = ["@", "Any", "Json", "Same", "Item"].contains(&base);
                assert!(
                    special || SECTIONS.contains_key(base),
                    "{} returns the unknown {base}",
                    member.name
                );
            }
        }
    }

    #[test]
    fn builds_what_is_inserted() {
        let insert = |section: &str, name: &str| member(section, name).unwrap().insert('^');
        assert_eq!(insert("Pm", "test"), "test(\"^\", () => {\n  \n})");
        assert_eq!(insert("Environment", "get"), "get(\"^\")");
        assert_eq!(insert("Response", "json"), "json()");
        assert_eq!(insert("Expectation", "equal"), "equal(^)");
        assert_eq!(insert("Expectation", "true"), "true");
        assert_eq!(
            member("Environment", "get").unwrap().argument(0),
            Some("variable")
        );
    }
}
