pub fn commands(text: &str) -> Result<Vec<Vec<String>>, String> {
    let text = if is_cmd_style(text) {
        from_cmd(text)
    } else {
        text.to_string()
    };
    let mut commands = Vec::new();
    let mut words = Vec::new();
    let mut chars = text.chars().peekable();
    let mut word = String::new();
    let mut started = false;
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => match chars.next() {
                Some('\n') => {}
                Some('\r') => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                }
                Some(next) => {
                    word.push(next);
                    started = true;
                }
                None => {}
            },
            '`' if matches!(chars.peek(), Some('\n') | Some('\r')) => {
                while matches!(chars.peek(), Some('\n') | Some('\r')) {
                    chars.next();
                }
            }
            '\'' => {
                started = true;
                single_quoted(&mut chars, &mut word)?;
            }
            '"' => {
                started = true;
                double_quoted(&mut chars, &mut word)?;
            }
            '$' if chars.peek() == Some(&'\'') => {
                chars.next();
                started = true;
                ansi_quoted(&mut chars, &mut word)?;
            }
            '\n' | ';' => {
                flush(&mut word, &mut started, &mut words);
                if !words.is_empty() {
                    commands.push(std::mem::take(&mut words));
                }
            }
            '&' | '|' if chars.peek() == Some(&ch) => {
                chars.next();
                flush(&mut word, &mut started, &mut words);
                if !words.is_empty() {
                    commands.push(std::mem::take(&mut words));
                }
            }
            ch if ch.is_whitespace() => flush(&mut word, &mut started, &mut words),
            ch => {
                word.push(ch);
                started = true;
            }
        }
    }
    flush(&mut word, &mut started, &mut words);
    if !words.is_empty() {
        commands.push(words);
    }
    Ok(commands)
}

fn flush(word: &mut String, started: &mut bool, words: &mut Vec<String>) {
    if *started {
        words.push(std::mem::take(word));
        *started = false;
    }
}

type Chars<'a> = std::iter::Peekable<std::str::Chars<'a>>;

fn single_quoted(chars: &mut Chars, word: &mut String) -> Result<(), String> {
    for ch in chars.by_ref() {
        if ch == '\'' {
            return Ok(());
        }
        word.push(ch);
    }
    Err("unterminated single quote".into())
}

fn double_quoted(chars: &mut Chars, word: &mut String) -> Result<(), String> {
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Ok(()),
            '\\' => match chars.next() {
                Some(next @ ('"' | '\\' | '$' | '`')) => word.push(next),
                Some('\n') => {}
                Some(next) => {
                    word.push('\\');
                    word.push(next);
                }
                None => break,
            },
            ch => word.push(ch),
        }
    }
    Err("unterminated double quote".into())
}

fn ansi_quoted(chars: &mut Chars, word: &mut String) -> Result<(), String> {
    while let Some(ch) = chars.next() {
        match ch {
            '\'' => return Ok(()),
            '\\' => {
                let Some(next) = chars.next() else { break };
                match next {
                    'n' => word.push('\n'),
                    't' => word.push('\t'),
                    'r' => word.push('\r'),
                    'a' => word.push('\u{7}'),
                    'b' => word.push('\u{8}'),
                    'e' | 'E' => word.push('\u{1b}'),
                    'f' => word.push('\u{c}'),
                    'v' => word.push('\u{b}'),
                    'x' => push_code(chars, word, 2, 16),
                    'u' => push_code(chars, word, 4, 16),
                    'U' => push_code(chars, word, 8, 16),
                    '0'..='7' => {
                        let mut digits = next.to_string();
                        while digits.len() < 3
                            && chars.peek().is_some_and(|c| ('0'..='7').contains(c))
                        {
                            digits.extend(chars.next());
                        }
                        if let Some(c) = u32::from_str_radix(&digits, 8)
                            .ok()
                            .and_then(char::from_u32)
                        {
                            word.push(c);
                        }
                    }
                    other => word.push(other),
                }
            }
            ch => word.push(ch),
        }
    }
    Err("unterminated $'...' quote".into())
}

fn push_code(chars: &mut Chars, word: &mut String, max: usize, radix: u32) {
    let mut digits = String::new();
    while digits.len() < max && chars.peek().is_some_and(|c| c.is_digit(radix)) {
        digits.extend(chars.next());
    }
    if let Some(c) = u32::from_str_radix(&digits, radix)
        .ok()
        .and_then(char::from_u32)
    {
        word.push(c);
    }
}

fn is_cmd_style(text: &str) -> bool {
    text.contains("^\"") || text.lines().any(|line| line.trim_end().ends_with(" ^"))
}

fn from_cmd(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '^' {
            output.push(ch);
            continue;
        }
        match chars.next() {
            Some('\r') => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
            }
            Some('\n') => {}
            Some(next) => output.push(next),
            None => {}
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        commands(text).unwrap().remove(0)
    }

    #[test]
    fn bash_quoting() {
        assert_eq!(
            words("curl 'https://a.test/x' \\\n  -H \"X-A: \\\"q\\\"\" --data-raw $'{\"a\":\"line\\n\\u00e9\"}'"),
            vec!["curl", "https://a.test/x", "-H", "X-A: \"q\"", "--data-raw", "{\"a\":\"line\n\u{e9}\"}"]
        );
        assert_eq!(words("curl 'it'\\''s'"), vec!["curl", "it's"]);
    }

    #[test]
    fn windows_cmd_quoting() {
        let text = "curl ^\"https://a.test/x?a=1^&b=2^\" ^\n  -H ^\"accept: */*^\" ^\n  --data-raw ^\"^{^\\^\"k^\\^\":1^}^\"";
        assert_eq!(
            words(text),
            vec![
                "curl",
                "https://a.test/x?a=1&b=2",
                "-H",
                "accept: */*",
                "--data-raw",
                "{\"k\":1}"
            ]
        );
    }

    #[test]
    fn powershell_continuation_and_several_commands() {
        let all = commands(
            "curl.exe https://a.test `\n  -H \"A: 1\"\ncurl https://b.test && curl https://c.test",
        )
        .unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0], vec!["curl.exe", "https://a.test", "-H", "A: 1"]);
    }
}
