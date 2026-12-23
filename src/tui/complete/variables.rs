use std::collections::HashMap;
use std::sync::LazyLock;

use super::{shorten, Found, Kind, Suggestion};
use crate::vars::{dynamic_names, dynamic_value, ResolvedVar, Vars};

const OPEN: &str = "{{";
const CLOSE: &str = "}}";
const ENVIRONMENT: &str = "$env.";
const DETAIL_WIDTH: usize = 40;

static EXAMPLES: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| {
    dynamic_names()
        .filter_map(|name| Some((name, dynamic_value(name)?)))
        .collect()
});

pub struct Opening {
    pub braces: usize,
    pub query: String,
}

pub fn opening(before: &[char]) -> Option<Opening> {
    let text: String = before.iter().collect();
    let at = text.rfind(OPEN)?;
    let typed = &text[at + OPEN.len()..];
    if typed.contains('}') {
        return None;
    }
    let braces = text[..at].chars().count();
    let query = typed.trim_start();
    Some(Opening {
        braces,
        query: query.to_string(),
    })
}

pub fn closing(after: &[char]) -> usize {
    let name = after
        .iter()
        .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '$' | ':' | ' '))
        .count();
    if after[name..].starts_with(&['}', '}']) {
        name + CLOSE.len()
    } else {
        0
    }
}

pub fn describe(var: &ResolvedVar) -> Suggestion {
    Suggestion::new(Kind::Variable, &var.name)
        .detail(shorten(&var.value, DETAIL_WIDTH))
        .doc(format!("{}\n\nfrom {}", var.value, var.source))
}

pub fn names(vars: &Vars) -> Vec<Suggestion> {
    vars.entries().iter().map(describe).collect()
}

fn process_variables() -> impl Iterator<Item = Suggestion> {
    let mut names: Vec<String> = std::env::vars_os()
        .filter_map(|(name, _)| name.into_string().ok())
        .filter(|name| !name.is_empty() && !name.starts_with('='))
        .collect();
    names.sort();
    names.into_iter().map(|name| {
        Suggestion::new(Kind::Variable, format!("{ENVIRONMENT}{name}"))
            .doc("Variable of the operating system. The value is not shown here.")
    })
}

pub fn placeholders(vars: &Vars, query: &str) -> Vec<Suggestion> {
    if query.starts_with(ENVIRONMENT) {
        return process_variables().collect();
    }
    let environment = Suggestion::new(Kind::Dynamic, ENVIRONMENT)
        .detail("operating system")
        .doc("A variable of the operating system, like {{$env.HOME}}.");
    let generated = dynamic_names().map(|name| {
        let example = EXAMPLES.get(name).map_or("", String::as_str);
        Suggestion::new(Kind::Dynamic, format!("${name}"))
            .detail(shorten(example, DETAIL_WIDTH))
            .doc(format!("A new value every time, like:\n{example}"))
    });
    names(vars)
        .into_iter()
        .chain([environment])
        .chain(generated)
        .collect()
}

pub fn wrap(item: Suggestion, before: &str, after: &str) -> Suggestion {
    let text = if item.label == ENVIRONMENT {
        format!("{before}{OPEN}{}", item.label)
    } else {
        format!("{before}{OPEN}{}{CLOSE}{after}", item.label)
    };
    item.insert(text)
}

pub fn suggest_text(vars: &Vars, before: &str, after: &str) -> Option<Found> {
    let before: Vec<char> = before.chars().collect();
    let after: Vec<char> = after.chars().collect();
    let opening = opening(&before)?;
    Some(Found {
        start: opening.braces,
        end: before.len() + closing(&after),
        items: placeholders(vars, &opening.query)
            .into_iter()
            .map(|item| wrap(item, "", ""))
            .collect(),
        query: opening.query,
        passive: false,
    })
}
