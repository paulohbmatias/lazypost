#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Word(String),
    Number,
    Text(String),
    Pattern,
    Symbol(&'static str),
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    Code,
    Comment,
    Text { value: String, quote: char },
}

#[derive(Debug)]
pub struct Lexed {
    pub tokens: Vec<Token>,
    pub end: End,
}

const LONG_SYMBOLS: [&str; 3] = ["...", "=>", "?."];
const SYMBOLS: [&str; 13] = [
    ".", ",", ":", ";", "(", ")", "[", "]", "{", "}", "=", "!", "?",
];

pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$')
}

struct Lexer<'a> {
    chars: &'a [char],
    at: usize,
    tokens: Vec<Token>,
    templates: Vec<usize>,
}

impl Lexer<'_> {
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.at + offset).copied()
    }

    fn starts_with(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(offset, c)| self.peek(offset) == Some(c))
    }

    fn take_while(&mut self, wanted: impl Fn(char) -> bool) -> String {
        let start = self.at;
        while self.peek(0).is_some_and(&wanted) {
            self.at += 1;
        }
        self.chars[start..self.at].iter().collect()
    }

    fn text(&mut self, quote: char) -> Option<End> {
        let mut value = String::new();
        while let Some(c) = self.peek(0) {
            self.at += 1;
            match c {
                '\\' => {
                    value.extend(self.peek(0));
                    self.at += 1;
                }
                c if c == quote => {
                    self.tokens.push(Token::Text(value));
                    return None;
                }
                '\n' if quote != '`' => {
                    self.tokens.push(Token::Text(value));
                    return None;
                }
                '$' if quote == '`' && self.peek(0) == Some('{') => {
                    self.at += 1;
                    self.tokens.push(Token::Text(value));
                    self.tokens.push(Token::Symbol(";"));
                    self.templates.push(0);
                    return None;
                }
                c => value.push(c),
            }
        }
        Some(End::Text { value, quote })
    }

    fn allows_pattern(&self) -> bool {
        match self.tokens.last() {
            Some(Token::Word(word)) => word == "return",
            Some(Token::Number | Token::Text(_) | Token::Pattern) => false,
            Some(Token::Symbol(symbol)) => !matches!(*symbol, ")" | "]" | "}"),
            _ => true,
        }
    }

    fn pattern(&mut self) {
        let mut in_class = false;
        self.at += 1;
        while let Some(c) = self.peek(0) {
            self.at += 1;
            match c {
                '\\' => self.at += 1,
                '[' => in_class = true,
                ']' => in_class = false,
                '/' if !in_class => break,
                '\n' => break,
                _ => {}
            }
        }
        self.take_while(char::is_alphanumeric);
        self.tokens.push(Token::Pattern);
    }

    fn brace(&mut self, symbol: &str) -> Option<bool> {
        let depth = self.templates.last_mut()?;
        match symbol {
            "{" => *depth += 1,
            "}" if *depth == 0 => {
                self.templates.pop();
                return Some(true);
            }
            "}" => *depth -= 1,
            _ => {}
        }
        Some(false)
    }

    fn run(mut self) -> Lexed {
        while let Some(c) = self.peek(0) {
            if c.is_whitespace() {
                self.at += 1;
            } else if self.starts_with("//") {
                self.take_while(|c| c != '\n');
                if self.at >= self.chars.len() {
                    return self.finish(End::Comment);
                }
            } else if self.starts_with("/*") {
                while self.at < self.chars.len() && !self.starts_with("*/") {
                    self.at += 1;
                }
                if self.at >= self.chars.len() {
                    return self.finish(End::Comment);
                }
                self.at += 2;
            } else if matches!(c, '"' | '\'' | '`') {
                self.at += 1;
                if let Some(end) = self.text(c) {
                    return self.finish(end);
                }
            } else if c.is_ascii_digit() {
                self.take_while(|c| is_word(c) || c == '.');
                self.tokens.push(Token::Number);
            } else if is_word(c) {
                let word = self.take_while(is_word);
                self.tokens.push(Token::Word(word));
            } else if c == '/' && self.allows_pattern() {
                self.pattern();
            } else if let Some(symbol) = LONG_SYMBOLS
                .into_iter()
                .chain(SYMBOLS)
                .find(|symbol| self.starts_with(symbol))
            {
                self.at += symbol.len();
                if self.brace(symbol) == Some(true) {
                    if let Some(end) = self.text('`') {
                        return self.finish(end);
                    }
                } else {
                    self.tokens.push(Token::Symbol(symbol));
                }
            } else {
                self.at += 1;
                self.tokens.push(Token::Other);
            }
        }
        self.finish(End::Code)
    }

    fn finish(self, end: End) -> Lexed {
        Lexed {
            tokens: self.tokens,
            end,
        }
    }
}

pub fn lex(code: &str) -> Lexed {
    let chars: Vec<char> = code.chars().collect();
    Lexer {
        chars: &chars,
        at: 0,
        tokens: Vec::new(),
        templates: Vec::new(),
    }
    .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(code: &str) -> End {
        lex(code).end
    }

    #[test]
    fn knows_where_the_code_stops() {
        assert_eq!(open("pm.get('a').b"), End::Code);
        assert_eq!(open("a // note"), End::Comment);
        assert_eq!(open("a /* note"), End::Comment);
        assert_eq!(open("a /* note */ + b"), End::Code);
        let text = |value: &str, quote| End::Text {
            value: value.into(),
            quote,
        };
        assert_eq!(open("get(\"na"), text("na", '"'));
        assert_eq!(open("`a ${b} c"), text(" c", '`'));
        assert_eq!(open("`a ${b"), End::Code);
        assert_eq!(open("`a ${ {b: 1}.b } c` + d"), End::Code);
        assert_eq!(open("x.match(/[/\"]/).y"), End::Code);
        assert_eq!(open("a / b / \"c"), text("c", '"'));
    }
}
