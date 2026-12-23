use serde_json::Value;

use super::api::{self, ANY, GLOBAL};
use super::lexer::Token;

const MAX_DEPTH: usize = 12;
const ITEM_CALLBACKS: [&str; 9] = [
    "forEach",
    "map",
    "filter",
    "find",
    "findIndex",
    "some",
    "every",
    "flatMap",
    "sort",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Type<'a> {
    Api(String),
    Json(&'a Value),
}

impl<'a> Type<'a> {
    pub fn any() -> Type<'a> {
        Type::Api(ANY.to_string())
    }

    fn api(name: &str) -> Type<'a> {
        Type::Api(name.to_string())
    }

    pub fn section(&self) -> &str {
        match self {
            Type::Api(name) => name.split('<').next().unwrap_or_default(),
            Type::Json(Value::Array(_)) => "Array",
            Type::Json(Value::String(_)) => "String",
            Type::Json(Value::Number(_)) => "Number",
            Type::Json(_) => ANY,
        }
    }

    fn inner(&self) -> Type<'a> {
        match self {
            Type::Api(name) => name
                .split_once('<')
                .and_then(|(_, rest)| rest.strip_suffix('>'))
                .map_or_else(Type::any, Type::api),
            Type::Json(_) => self.clone(),
        }
    }

    fn awaited(self) -> Type<'a> {
        if self.section() == "Promise" {
            self.inner()
        } else {
            self
        }
    }

    fn item(&self) -> Type<'a> {
        match self {
            Type::Json(Value::Array(items)) => items.first().map_or_else(Type::any, Type::Json),
            Type::Api(_) if self.section() == "Array" => self.inner(),
            _ => Type::any(),
        }
    }
}

pub struct Inference<'a> {
    pub tokens: &'a [Token],
    pub json: Option<&'a Value>,
}

fn symbol(token: Option<&Token>, wanted: &str) -> bool {
    matches!(token, Some(Token::Symbol(found)) if *found == wanted)
}

fn word(token: Option<&Token>) -> Option<&str> {
    match token {
        Some(Token::Word(word)) => Some(word),
        _ => None,
    }
}

fn is_declaration(token: Option<&Token>) -> bool {
    matches!(word(token), Some("const" | "let" | "var"))
}

fn is_dot(token: Option<&Token>) -> bool {
    symbol(token, ".") || symbol(token, "?.")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub open: usize,
    pub argument: usize,
}

impl<'a> Inference<'a> {
    fn token(&self, index: usize) -> Option<&'a Token> {
        self.tokens.get(index)
    }

    fn before(&self, index: usize, back: usize) -> Option<&'a Token> {
        self.tokens.get(index.checked_sub(back)?)
    }

    fn close_of(&self, open: usize) -> usize {
        let mut depth = 0;
        for (index, token) in self.tokens.iter().enumerate().skip(open) {
            match token {
                Token::Symbol("(" | "[" | "{") => depth += 1,
                Token::Symbol(")" | "]" | "}") => {
                    depth -= 1;
                    if depth == 0 {
                        return index;
                    }
                }
                _ => {}
            }
        }
        self.tokens.len()
    }

    fn open_of(&self, close: usize) -> Option<usize> {
        let mut depth = 0;
        for index in (0..=close).rev() {
            match &self.tokens[index] {
                Token::Symbol(")" | "]" | "}") => depth += 1,
                Token::Symbol("(" | "[" | "{") => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(index);
                    }
                }
                _ => {}
            }
        }
        None
    }

    pub fn enclosing(&self, from: usize) -> Option<Call> {
        let mut depth = 0;
        let mut argument = 0;
        for index in (0..from).rev() {
            match &self.tokens[index] {
                Token::Symbol(")" | "]" | "}") => depth += 1,
                Token::Symbol("(" | "[" | "{") if depth == 0 => {
                    return Some(Call {
                        open: index,
                        argument,
                    })
                }
                Token::Symbol("(" | "[" | "{") => depth -= 1,
                Token::Symbol(",") if depth == 0 => argument += 1,
                _ => {}
            }
        }
        None
    }

    pub fn chain_start(&self, end: usize) -> usize {
        let mut at = end;
        while let Some(token) = self.before(at, 1) {
            match token {
                Token::Symbol(")" | "]") => {
                    let Some(open) = self.open_of(at - 1) else {
                        break;
                    };
                    at = open;
                    let continues = matches!(
                        self.before(at, 1),
                        Some(Token::Word(_) | Token::Symbol(")" | "]"))
                    );
                    if continues {
                        continue;
                    }
                }
                Token::Word(_) | Token::Text(_) => at -= 1,
                _ => break,
            }
            if !is_dot(self.before(at, 1)) {
                break;
            }
            at -= 1;
        }
        at
    }

    pub fn receiver(&self, end: usize) -> Type<'a> {
        self.expression(self.chain_start(end), end, 0).0
    }

    pub fn callee(&self, open: usize) -> Option<(Type<'a>, &'a str)> {
        let name = word(self.before(open, 1))?;
        let owner = if is_dot(self.before(open, 2)) {
            self.receiver(open - 2)
        } else {
            Type::api(GLOBAL)
        };
        Some((owner, name))
    }

    fn expression(&self, start: usize, limit: usize, depth: usize) -> (Type<'a>, usize) {
        if depth > MAX_DEPTH || start >= limit {
            return (Type::any(), limit);
        }
        let (mut value, mut at) = match self.token(start) {
            Some(Token::Word(name)) => match name.as_str() {
                "await" => {
                    let (value, at) = self.expression(start + 1, limit, depth + 1);
                    return (value.awaited(), at);
                }
                "new" => match word(self.token(start + 1)) {
                    Some("Date") => (Type::api("Date"), self.close_of(start + 2) + 1),
                    _ => return (Type::any(), limit),
                },
                name => {
                    let declared = self.declared(name, start, depth + 1);
                    let is_call = symbol(self.token(start + 1), "(") && start + 1 < limit;
                    match declared {
                        Some(value) => (value, start + 1),
                        None if is_call => {
                            let owner = Type::api(GLOBAL);
                            let value = self.call(&owner, name, start + 1, depth);
                            (value, self.close_of(start + 1) + 1)
                        }
                        None => (self.property(&Type::api(GLOBAL), name), start + 1),
                    }
                }
            },
            Some(Token::Text(_)) => (Type::api("String"), start + 1),
            Some(Token::Number) => (Type::api("Number"), start + 1),
            Some(Token::Symbol("[")) => (Type::api("Array"), self.close_of(start) + 1),
            Some(Token::Symbol("(")) => {
                let close = self.close_of(start);
                let (value, _) = self.expression(start + 1, close, depth + 1);
                (value, close + 1)
            }
            _ => return (Type::any(), limit),
        };
        while at < limit {
            if is_dot(self.token(at)) {
                let Some(name) = word(self.token(at + 1)).filter(|_| at + 1 < limit) else {
                    break;
                };
                if symbol(self.token(at + 2), "(") && at + 2 < limit {
                    value = self.call(&value, name, at + 2, depth);
                    at = self.close_of(at + 2) + 1;
                } else {
                    value = self.property(&value, name);
                    at += 2;
                }
            } else if symbol(self.token(at), "[") {
                value = match self.token(at + 1) {
                    Some(Token::Text(key)) => self.property(&value, key),
                    _ => value.item(),
                };
                at = self.close_of(at) + 1;
            } else if symbol(self.token(at), "(") {
                value = match value.section() {
                    "MomentStatic" => Type::api("Moment"),
                    _ => Type::any(),
                };
                at = self.close_of(at) + 1;
            } else {
                break;
            }
        }
        (value, at)
    }

    fn property(&self, owner: &Type<'a>, name: &str) -> Type<'a> {
        if let Type::Json(Value::Object(map)) = owner {
            return map.get(name).map_or_else(Type::any, Type::Json);
        }
        let section = owner.section();
        if (section, name) == (GLOBAL, "assert") {
            return Type::api("Assert");
        }
        api::member(section, name).map_or_else(Type::any, |member| {
            Type::api(api::returned(section, member))
        })
    }

    fn call(&self, owner: &Type<'a>, name: &str, open: usize, depth: usize) -> Type<'a> {
        let section = owner.section();
        let first = || {
            let close = self.close_of(open);
            self.expression(open + 1, close, depth + 1).0
        };
        match (section, name) {
            (GLOBAL | "Pm", "expect") => {
                let is_response = matches!(first().section(), "Response" | "Reply");
                return Type::api(if is_response {
                    "ResponseExpectation"
                } else {
                    "Expectation"
                });
            }
            (GLOBAL, "require") => return self.module(open),
            ("JSON", "parse") => {
                let is_body = word(self.token(open + 1)) == Some("responseBody");
                return match self.json {
                    Some(json) if is_body => Type::Json(json),
                    _ => Type::any(),
                };
            }
            _ => {}
        }
        let Some(member) = api::member(section, name) else {
            return Type::any();
        };
        match api::returned(section, member) {
            "Json" => self.json.map_or_else(Type::any, Type::Json),
            "Same" => owner.clone(),
            "Item" => owner.item(),
            other => Type::api(other),
        }
    }

    fn module(&self, open: usize) -> Type<'a> {
        let Some(Token::Text(name)) = self.token(open + 1) else {
            return Type::any();
        };
        Type::api(match name.as_str() {
            "lodash" => "Lodash",
            "crypto-js" => "CryptoJS",
            "moment" => "MomentStatic",
            "uuid" => "Uuid",
            _ => ANY,
        })
    }

    pub fn subject(&self, end: usize) -> Option<Type<'a>> {
        let start = self.chain_start(end);
        (start..end).find_map(|index| {
            let is_expect = word(self.token(index)) == Some("expect")
                && symbol(self.token(index + 1), "(")
                && index + 1 < end;
            is_expect.then(|| {
                let close = self.close_of(index + 1);
                self.expression(index + 2, close, 0).0
            })
        })
    }

    fn declared(&self, name: &str, before: usize, depth: usize) -> Option<Type<'a>> {
        if depth > MAX_DEPTH {
            return Some(Type::any());
        }
        (0..before)
            .rev()
            .filter(|index| word(self.token(*index)) == Some(name))
            .filter(|index| !is_dot(self.before(*index, 1)))
            .find_map(|index| self.declaration(index, depth))
    }

    pub fn declaration(&self, index: usize, depth: usize) -> Option<Type<'a>> {
        let limit = self.tokens.len();
        if is_declaration(self.before(index, 1)) {
            return Some(if symbol(self.token(index + 1), "=") {
                self.expression(index + 2, limit, depth + 1).0
            } else if word(self.token(index + 1)) == Some("of") {
                self.expression(index + 2, limit, depth + 1).0.item()
            } else {
                Type::any()
            });
        }
        if word(self.before(index, 1)) == Some("function") {
            return Some(Type::any());
        }
        self.unpacked(index, depth)
            .or_else(|| self.parameter(index, depth))
    }

    fn unpacked(&self, index: usize, depth: usize) -> Option<Type<'a>> {
        let group = self.enclosing(index)?;
        let is_object = symbol(self.token(group.open), "{");
        let is_list = symbol(self.token(group.open), "[");
        if !(is_object || is_list) || !is_declaration(self.before(group.open, 1)) {
            return None;
        }
        if symbol(self.token(index + 1), ":") {
            return None;
        }
        let close = self.close_of(group.open);
        let source = if symbol(self.token(close + 1), "=") {
            self.expression(close + 2, self.tokens.len(), depth + 1).0
        } else if word(self.token(close + 1)) == Some("of") {
            self.expression(close + 2, self.tokens.len(), depth + 1)
                .0
                .item()
        } else {
            Type::any()
        };
        if is_list {
            return Some(source.item());
        }
        let renamed = symbol(self.before(index, 1), ":");
        let name = word(self.before(index, if renamed { 2 } else { 0 }))?;
        Some(self.property(&source, name))
    }

    fn parameter(&self, index: usize, depth: usize) -> Option<Type<'a>> {
        let (start, position) = if symbol(self.token(index + 1), "=>") {
            (index, 0)
        } else {
            let group = self.enclosing(index)?;
            let is_list = symbol(self.token(group.open), "(")
                && symbol(self.token(self.close_of(group.open) + 1), "=>");
            if !is_list {
                return None;
            }
            (group.open, group.argument)
        };
        let start = if word(self.before(start, 1)) == Some("async") {
            start - 1
        } else {
            start
        };
        Some(self.passed(start, position, depth))
    }

    fn passed(&self, start: usize, position: usize, depth: usize) -> Type<'a> {
        let Some(call) = self.enclosing(start) else {
            return Type::any();
        };
        let Some(name) = word(self.before(call.open, 1)) else {
            return Type::any();
        };
        if !is_dot(self.before(call.open, 2)) {
            return Type::any();
        }
        let end = call.open - 2;
        let owner = self.expression(self.chain_start(end), end, depth + 1).0;
        match (owner.section(), name) {
            ("Array", "sort") => owner.item(),
            ("Array", "reduce") if position == 1 => owner.item(),
            ("Array", name) if position == 0 && ITEM_CALLBACKS.contains(&name) => owner.item(),
            ("Lodash", _) if position == 0 && call.argument > 0 => {
                self.expression(call.open + 1, start, depth + 1).0.item()
            }
            ("Pm", "sendRequest") if position == 1 => Type::api("Reply"),
            ("Promise", "then") if position == 0 => owner.inner(),
            _ => Type::any(),
        }
    }

    pub fn locals(&self) -> Vec<(String, Type<'a>)> {
        let mut found: Vec<(String, Type<'a>)> = Vec::new();
        for index in (0..self.tokens.len()).rev() {
            let Some(name) = word(self.token(index)) else {
                continue;
            };
            let is_known = found.iter().any(|(known, _)| known == name);
            if is_known || is_dot(self.before(index, 1)) || is_declaration(self.token(index)) {
                continue;
            }
            if let Some(value) = self.declaration(index, 0) {
                found.push((name.to_string(), value));
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::lexer::lex;
    use super::*;

    fn infer<T>(code: &str, read: impl FnOnce(Type) -> T) -> T {
        let lexed = lex(code);
        let json = json!({ "user": { "name": "Ana" }, "items": [{ "id": 7 }], "total": 3 });
        let inference = Inference {
            tokens: &lexed.tokens,
            json: Some(&json),
        };
        read(inference.receiver(lexed.tokens.len()))
    }

    fn section(code: &str) -> String {
        infer(code, |found| found.section().to_string())
    }

    fn value(code: &str) -> Value {
        infer(code, |found| match found {
            Type::Json(value) => value.clone(),
            Type::Api(name) => panic!("{code} is {name}"),
        })
    }

    #[test]
    fn follows_the_postman_api() {
        assert_eq!(section("pm.response"), "Response");
        assert_eq!(section("pm.response.headers.get('x')"), "String");
        assert_eq!(section("pm.expect(1).to.not"), "Expectation");
        assert_eq!(
            section("pm.expect(pm.response).to.have"),
            "ResponseExpectation"
        );
        assert_eq!(section("const r = await pm.sendRequest('x'); r"), "Reply");
        assert_eq!(section("pm.sendRequest('x', (err, res) => { res"), "Reply");
        assert_eq!(section("(await pm.vault.get('x'))"), "String");
        assert_eq!(
            section("const m = require('moment'); m().add(1, 'days')"),
            "Moment"
        );
        assert_eq!(section("CryptoJS.SHA256('a').toString()"), "String");
        assert_eq!(section("nothing.here"), "Any");
    }

    #[test]
    fn follows_the_real_response() {
        let user = json!({ "name": "Ana" });
        let item = json!({ "id": 7 });
        assert_eq!(value("pm.response.json().user"), user);
        assert_eq!(value("JSON.parse(responseBody)[\"user\"]"), user);
        assert_eq!(value("const body = pm.response.json();\nbody.user"), user);
        assert_eq!(value("const { user } = pm.response.json(); user"), user);
        assert_eq!(value("const { user: u } = pm.response.json(); u"), user);
        assert_eq!(value("const b = pm.response.json(); b.items[0]"), item);
        assert_eq!(value("pm.response.json().items.map((it) => it"), item);
        assert_eq!(value("pm.response.json().items.forEach(it => { it"), item);
        assert_eq!(
            value("for (const it of pm.response.json().items) { it"),
            item
        );
        assert_eq!(value("_.each(pm.response.json().items, (it) => it"), item);
        assert_eq!(
            value("pm.response.json().items.filter((a) => a.id).at(0)"),
            item
        );
        assert_eq!(section("let a = a; a"), "Any");
    }
}
