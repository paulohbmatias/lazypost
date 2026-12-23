mod api;
mod infer;
mod lexer;
mod snippets;
#[cfg(test)]
mod tests;

use serde_json::Value;

use self::api::{Member, ANY, GLOBAL};
use self::infer::{Inference, Type};
use self::lexer::{is_word, lex, End, Token};
use super::headers::{HEADERS, MEDIA_TYPES};
use super::variables;
use super::{shorten, Found, Kind, Scene, Suggestion, CARET};
use crate::tui::editor::Pos;
use crate::vars::{Scope, Vars};

const PREVIEW_WIDTH: usize = 40;
const DOC_WIDTH: usize = 400;
const DEEPEST_PATH: usize = 5;
const MOST_PATHS: usize = 300;
const KEYWORDS: [&str; 14] = [
    "const", "let", "return", "if", "else", "for", "while", "function", "async", "await", "new",
    "throw", "typeof", "true",
];
const DECLARING: [&str; 5] = ["const", "let", "var", "function", "class"];
const ONLY_AFTER: [&str; 8] = [
    "response",
    "cookies",
    "responseBody",
    "responseCode",
    "responseHeaders",
    "responseTime",
    "responseCookies",
    "tests",
];
const TYPES: [&str; 9] = [
    "string",
    "number",
    "boolean",
    "object",
    "array",
    "null",
    "undefined",
    "function",
    "date",
];
const MODULES: [(&str, &str); 7] = [
    ("lodash", "Lists, objects and text."),
    ("crypto-js", "Hashes, signatures and encryption."),
    ("moment", "Dates."),
    ("uuid", "Random UUIDs."),
    ("chai", "expect and assert."),
    ("ajv", "JSON Schema validator."),
    ("tv4", "JSON Schema validator."),
];
const REQUEST_FIELDS: [(&str, &str, &str); 4] = [
    ("url", "url: \"$\"", "Address of the request."),
    ("method", "method: \"$\"", "HTTP method."),
    (
        "header",
        "header: { \"$\": \"\" }",
        "Headers, as an object.",
    ),
    (
        "body",
        "body: { mode: \"raw\", raw: JSON.stringify({$}) }",
        "Body: mode is raw, urlencoded, formdata or graphql.",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Pre,
    Post,
}

impl Stage {
    pub fn named(name: &str) -> Option<Stage> {
        match name {
            "pre" => Some(Stage::Pre),
            "post" => Some(Stage::Post),
            _ => None,
        }
    }
}

struct Cursor<'a> {
    scene: &'a Scene<'a>,
    stage: Stage,
    inference: Inference<'a>,
    column: usize,
    after: &'a [char],
    at_line_start: bool,
    manual: bool,
}

pub fn suggest(
    scene: &Scene,
    stage: Stage,
    lines: &[String],
    cursor: Pos,
    first_row: usize,
    manual: bool,
) -> Option<Found> {
    let row = cursor.row.checked_sub(first_row)?;
    let chars: Vec<char> = lines.get(row)?.chars().collect();
    let (before, after) = chars.split_at(cursor.col.min(chars.len()));
    let mut code = lines[..row].join("\n");
    code.push('\n');
    code.extend(before);
    let lexed = lex(&code);
    let word: String = match lexed.end {
        End::Code => {
            let length = before.iter().rev().take_while(|c| is_word(**c)).count();
            before[before.len() - length..].iter().collect()
        }
        _ => String::new(),
    };
    let kept = lexed.tokens.len() - usize::from(!word.is_empty());
    let line_start = before.len() - word.chars().count();
    let cursor = Cursor {
        scene,
        stage,
        inference: Inference {
            tokens: &lexed.tokens[..kept],
            json: scene.response.and_then(|response| response.json.as_ref()),
        },
        column: before.len(),
        after,
        at_line_start: before[..line_start].iter().all(|c| c.is_whitespace()),
        manual,
    };
    match lexed.end {
        End::Comment => None,
        End::Text { value, quote } => cursor.text(&value, quote),
        End::Code => cursor.code(&word),
    }
}

fn is_identifier(name: &str) -> bool {
    name.chars().all(is_word) && !name.starts_with(|c: char| c.is_ascii_digit())
}

fn preview(value: &Value) -> String {
    match value {
        Value::Array(items) => format!("[{} items]", items.len()),
        Value::Object(fields) if fields.len() > 3 => format!("{{{} fields}}", fields.len()),
        other => shorten(&other.to_string(), PREVIEW_WIDTH),
    }
}

fn pretty(value: &Value) -> String {
    let text = serde_json::to_string_pretty(value).unwrap_or_default();
    match text.char_indices().nth(DOC_WIDTH) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

fn describe_type(value: &Type) -> String {
    match value {
        Type::Json(value) => preview(value),
        Type::Api(name) if name == ANY => String::new(),
        Type::Api(name) => name.clone(),
    }
}

fn paths(value: &Value, prefix: &str, depth: usize, found: &mut Vec<Suggestion>) {
    let children: Vec<(String, &Value)> = match value {
        Value::Object(fields) => fields
            .iter()
            .map(|(name, child)| match prefix {
                "" => (name.clone(), child),
                prefix => (format!("{prefix}.{name}"), child),
            })
            .collect(),
        Value::Array(items) => items
            .first()
            .map(|child| (format!("{prefix}[0]"), child))
            .into_iter()
            .collect(),
        _ => return,
    };
    for (path, child) in children {
        if found.len() >= MOST_PATHS || depth >= DEEPEST_PATH {
            return;
        }
        found.push(json_item(path.clone(), child));
        paths(child, &path, depth + 1, found);
    }
}

fn json_item(label: String, value: &Value) -> Suggestion {
    Suggestion::new(Kind::Property, label)
        .detail(preview(value))
        .doc(format!("In the last response:\n{}", pretty(value)))
}

fn keys_of(value: Option<Type>) -> Vec<Suggestion> {
    match value {
        Some(Type::Json(Value::Object(fields))) => fields
            .iter()
            .map(|(name, value)| json_item(name.clone(), value))
            .collect(),
        _ => Vec::new(),
    }
}

fn scoped(vars: &Vars, section: &str) -> Vec<Suggestion> {
    let scope = match section {
        "Environment" => Scope::Environment,
        "Collection" => Scope::Collection,
        "Globals" => Scope::Globals,
        "Vault" => Scope::Vault,
        _ => Scope::All,
    };
    let mut names = variables::names(&vars.scoped(scope));
    for item in &mut names {
        if let Some(name) = item.label.strip_prefix(crate::vars::VAULT_PREFIX) {
            item.label = name.to_string();
            item.insert = item.label.clone();
        }
    }
    names
}

impl Cursor<'_> {
    fn found(&self, query: &str, items: Vec<Suggestion>) -> Option<Found> {
        Some(Found {
            start: self.column - query.chars().count(),
            end: self.column,
            query: query.to_string(),
            items,
            passive: false,
        })
    }

    fn token(&self, back: usize) -> Option<&Token> {
        let tokens = self.inference.tokens;
        tokens.get(tokens.len().checked_sub(back)?)
    }

    fn follows(&self, symbol: &str) -> bool {
        matches!(self.token(1), Some(Token::Symbol(found)) if *found == symbol)
    }

    fn member(&self, section: &str, member: &Member) -> Suggestion {
        let is_called = self.after.first() == Some(&'(');
        let returns = api::returned(section, member).trim_end_matches("<Any>");
        let result = match returns {
            ANY | "Json" | "Same" | "Item" => String::new(),
            other if other == section => String::new(),
            other => format!(": {other}"),
        };
        let kind = if member.arguments.is_some() {
            Kind::Method
        } else {
            Kind::Property
        };
        Suggestion::new(kind, member.name)
            .insert(if is_called {
                member.name.to_string()
            } else {
                member.insert(CARET)
            })
            .detail(member.arguments.map_or_else(
                || result.trim_start_matches(": ").to_string(),
                |arguments| shorten(&format!("({arguments})"), PREVIEW_WIDTH),
            ))
            .doc(format!("{}{result}\n\n{}", member.signature(), member.doc))
    }

    fn is_available(&self, member: &Member) -> bool {
        self.stage == Stage::Post || !ONLY_AFTER.contains(&member.name)
    }

    fn members(&self, section: &str) -> Vec<Suggestion> {
        api::members(section)
            .into_iter()
            .filter(|member| !matches!(section, "Pm" | GLOBAL) || self.is_available(member))
            .map(|member| self.member(section, member))
            .collect()
    }

    fn code(&self, word: &str) -> Option<Found> {
        if self.follows(".") || self.follows("?.") {
            let receiver = self
                .inference
                .receiver(self.inference.tokens.len().saturating_sub(1));
            return self.found(word, self.members_of(receiver));
        }
        if word.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        if let Some(Token::Word(previous)) = self.token(1) {
            if DECLARING.contains(&previous.as_str()) {
                return None;
            }
        }
        if let Some(fields) = self.request_fields() {
            return self.found(word, fields);
        }
        if word.is_empty() && !self.manual {
            return None;
        }
        self.found(word, self.names())
    }

    fn members_of(&self, receiver: Type) -> Vec<Suggestion> {
        let mut items: Vec<Suggestion> = keys_of(Some(receiver.clone()))
            .into_iter()
            .map(|item| {
                if is_identifier(&item.label) {
                    return item;
                }
                let access = format!("[{:?}]", item.label);
                item.insert(access).back(1)
            })
            .collect();
        let section = receiver.section();
        if section == "Array" {
            let first = Suggestion::new(Kind::Property, "[0]")
                .doc("The first item.")
                .back(1);
            items.push(first);
        }
        items.extend(self.members(section));
        items
    }

    fn names(&self) -> Vec<Suggestion> {
        let mut items: Vec<Suggestion> = self
            .inference
            .locals()
            .into_iter()
            .map(|(name, value)| {
                let doc = match &value {
                    Type::Json(value) => format!("In the last response:\n{}", pretty(value)),
                    Type::Api(_) => "Declared in this script.".to_string(),
                };
                Suggestion::new(Kind::Local, name)
                    .detail(describe_type(&value))
                    .doc(doc)
            })
            .collect();
        items.extend(self.members(GLOBAL));
        if self.at_line_start {
            items.extend(snippets::all(self.stage, self.scene.response));
        }
        items.extend(KEYWORDS.map(|word| {
            Suggestion::new(Kind::Value, word)
                .detail("keyword")
                .doc("JavaScript keyword.")
        }));
        items
    }

    fn request_fields(&self) -> Option<Vec<Suggestion>> {
        if !(self.follows("{") || self.follows(",")) {
            return None;
        }
        let object = self.inference.enclosing(self.inference.tokens.len())?;
        let is_object = self.inference.tokens[object.open] == Token::Symbol("{");
        let call = self.inference.enclosing(object.open)?;
        let (owner, name) = self.inference.callee(call.open)?;
        let is_request = is_object && call.argument == 0 && owner.section() == "Pm";
        if !is_request || name != "sendRequest" {
            return None;
        }
        Some(
            REQUEST_FIELDS
                .iter()
                .map(|(name, insert, doc)| {
                    Suggestion::new(Kind::Field, *name)
                        .insert(insert.replace('$', &CARET.to_string()))
                        .doc(*doc)
                })
                .collect(),
        )
    }

    fn text(&self, value: &str, quote: char) -> Option<Found> {
        if value.contains('\n') {
            return None;
        }
        let after: String = self.after.iter().collect();
        if let Some(found) = variables::suggest_text(&self.scene.vars, value, &after) {
            let offset = self.column.checked_sub(value.chars().count())?;
            return Some(Found {
                start: found.start + offset,
                end: found.end + offset,
                ..found
            });
        }
        let mut items = self.argument()?;
        let is_closed = after.contains(quote);
        for item in &mut items {
            if !is_closed {
                item.insert = format!("{}{quote}", item.insert);
            }
        }
        self.found(value, items)
    }

    fn argument(&self) -> Option<Vec<Suggestion>> {
        let end = self.inference.tokens.len();
        let values = |values: &[&str]| -> Vec<Suggestion> {
            values
                .iter()
                .map(|value| Suggestion::new(Kind::Value, *value))
                .collect()
        };
        if self.follows("[") {
            return Some(keys_of(Some(self.inference.receiver(end - 1))));
        }
        if self.follows(":") {
            let key = match self.token(2)? {
                Token::Word(key) | Token::Text(key) => key.to_lowercase(),
                _ => return None,
            };
            return match key.as_str() {
                "method" => Some(values(&["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"])),
                "mode" => Some(values(&["raw", "urlencoded", "formdata", "graphql"])),
                "content-type" | "accept" => Some(values(MEDIA_TYPES)),
                _ => None,
            };
        }
        let call = self.inference.enclosing(end)?;
        let (owner, name) = self.inference.callee(call.open)?;
        let section = owner.section().to_string();
        let member = api::member(&section, name)?;
        let argument = match name {
            "keys" => member.argument(0)?,
            _ => member.argument(call.argument)?,
        };
        let subject = || {
            let end = call.open.checked_sub(2)?;
            self.inference.subject(end)
        };
        Some(match argument {
            "variable" if section == "Postman" && name.contains("Environment") => {
                scoped(&self.scene.vars, "Environment")
            }
            "variable" if section == "Postman" => scoped(&self.scene.vars, "Globals"),
            "variable" => scoped(&self.scene.vars, &section),
            "header" => HEADERS
                .iter()
                .map(|header| Suggestion::new(Kind::Header, header.name).doc(header.doc))
                .collect(),
            "response header" => self.response_headers(),
            "cookie" => self.cookies(),
            "property" => keys_of(subject()),
            "path" => {
                let root = if section == "ResponseExpectation" {
                    self.inference.json.cloned().map(Type::Json)
                } else {
                    subject()
                };
                let mut found = Vec::new();
                if let Some(Type::Json(value)) = root {
                    paths(&value, "", 0, &mut found);
                }
                found
            }
            "type" => values(&TYPES),
            "module" => MODULES
                .iter()
                .map(|(name, doc)| Suggestion::new(Kind::Value, *name).doc(*doc))
                .collect(),
            "request" => self
                .scene
                .workspace
                .order
                .iter()
                .map(|path| {
                    Suggestion::new(Kind::Value, self.scene.workspace.request_name(path))
                        .detail(self.scene.workspace.relative(path))
                })
                .collect(),
            _ => return None,
        })
    }

    fn response_headers(&self) -> Vec<Suggestion> {
        let headers = self.scene.response.map(|response| &response.headers);
        headers
            .into_iter()
            .flatten()
            .map(|(name, value)| {
                Suggestion::new(Kind::Header, name)
                    .detail(shorten(value, PREVIEW_WIDTH))
                    .doc(format!("In the last response:\n{value}"))
            })
            .collect()
    }

    fn cookies(&self) -> Vec<Suggestion> {
        let headers = self.scene.response.map(|response| &response.headers);
        headers
            .into_iter()
            .flatten()
            .filter(|(name, _)| name.eq_ignore_ascii_case("set-cookie"))
            .filter_map(|(_, value)| value.split(';').next()?.split_once('='))
            .map(|(name, value)| {
                Suggestion::new(Kind::Value, name.trim())
                    .detail(shorten(value.trim(), PREVIEW_WIDTH))
                    .doc("Cookie set by the last response.")
            })
            .collect()
    }
}
