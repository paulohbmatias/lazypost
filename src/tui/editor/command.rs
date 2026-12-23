use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::fold::FoldCommand;
use super::marks::is_mark;
use super::motion::Motion;
use super::object::{ObjectKind, TextObject};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Delete,
    Change,
    Yank,
    Indent,
    Outdent,
    Lower,
    Upper,
    ToggleCase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Motion(Motion),
    Object(TextObject),
    Lines,
    Chars { before: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertAt {
    Before,
    After,
    LineStart,
    LineEnd,
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    LineDown,
    LineUp,
    HalfDown,
    HalfUp,
    PageDown,
    PageUp,
    CursorTop,
    CursorCenter,
    CursorBottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Move(Motion),
    Operate(Operator, Target),
    Insert(InsertAt),
    Paste { before: bool },
    Replace(char),
    ToggleCaseChar,
    Join,
    Undo,
    Redo,
    Repeat,
    Visual { line: bool },
    Search { forward: bool },
    Scroll(Scroll),
    CommandLine,
    SaveAndClose,
    CloseWithoutSaving,
    Leader,
    Fold(FoldCommand),
    Hover,
    Jump,
    OperateToJump(Operator),
    SetMark(char),
    RecordMacro(char),
    PlayMacro(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub count: usize,
    pub explicit_count: bool,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parsed<T> {
    Pending,
    Invalid,
    Done(T),
}

pub fn plain_char(key: &KeyEvent) -> Option<char> {
    let is_shortcut = key
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
    match key.code {
        KeyCode::Char(c) if !is_shortcut => Some(c),
        _ => None,
    }
}

pub fn ctrl(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT)
}

struct Cursor<'a> {
    keys: &'a [KeyEvent],
    index: usize,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<&'a KeyEvent> {
        self.keys.get(self.index)
    }

    fn next(&mut self) -> Option<&'a KeyEvent> {
        let key = self.keys.get(self.index)?;
        self.index += 1;
        Some(key)
    }

    fn count(&mut self) -> Option<usize> {
        let mut count: Option<usize> = None;
        while let Some(digit) = self
            .peek()
            .and_then(plain_char)
            .and_then(|c| c.to_digit(10))
        {
            if digit == 0 && count.is_none() {
                break;
            }
            count = Some(
                count
                    .unwrap_or(0)
                    .saturating_mul(10)
                    .saturating_add(digit as usize)
                    .min(9999),
            );
            self.index += 1;
        }
        count
    }
}

macro_rules! next_or_pending {
    ($cursor:expr) => {
        match $cursor.next() {
            Some(key) => key,
            None => return Parsed::Pending,
        }
    };
}

fn motion(cursor: &mut Cursor) -> Parsed<Motion> {
    let key = next_or_pending!(cursor);
    if ctrl(key) {
        return Parsed::Invalid;
    }
    let found = match key.code {
        KeyCode::Left | KeyCode::Backspace => Motion::Left,
        KeyCode::Right => Motion::Right,
        KeyCode::Up => Motion::Up,
        KeyCode::Down => Motion::Down,
        KeyCode::Home => Motion::LineStart,
        KeyCode::End => Motion::LineEnd,
        KeyCode::Enter => Motion::NextLineStart,
        KeyCode::Char(c) => match c {
            'h' => Motion::Left,
            'l' => Motion::Right,
            'j' => Motion::Down,
            'k' => Motion::Up,
            '+' => Motion::NextLineStart,
            '-' => Motion::PreviousLineStart,
            'w' => Motion::WordForward { big: false },
            'W' => Motion::WordForward { big: true },
            'b' => Motion::WordBackward { big: false },
            'B' => Motion::WordBackward { big: true },
            'e' => Motion::WordEnd { big: false },
            'E' => Motion::WordEnd { big: true },
            '0' => Motion::LineStart,
            '^' | '_' => Motion::FirstNonBlank,
            '$' => Motion::LineEnd,
            'G' => Motion::FileEnd,
            '%' => Motion::MatchPair,
            '{' => Motion::ParagraphBackward,
            '}' => Motion::ParagraphForward,
            'H' => Motion::ScreenTop,
            'M' => Motion::ScreenMiddle,
            'L' => Motion::ScreenBottom,
            'n' => Motion::SearchNext { reverse: false },
            'N' => Motion::SearchNext { reverse: true },
            '*' => Motion::SearchWord { forward: true },
            '#' => Motion::SearchWord { forward: false },
            ';' => Motion::RepeatFind { reverse: false },
            ',' => Motion::RepeatFind { reverse: true },
            'f' | 'F' | 't' | 'T' => {
                let target = next_or_pending!(cursor);
                let Some(target) = plain_char(target) else {
                    return Parsed::Invalid;
                };
                Motion::Find {
                    target,
                    forward: c.is_lowercase(),
                    till: c.eq_ignore_ascii_case(&'t'),
                }
            }
            '\'' | '`' => {
                let name = next_or_pending!(cursor);
                let Some(name) = plain_char(name).filter(|name| is_mark(*name)) else {
                    return Parsed::Invalid;
                };
                Motion::Mark {
                    name,
                    line: c == '\'',
                }
            }
            'g' => match next_or_pending!(cursor).code {
                KeyCode::Char('g') => Motion::FileStart,
                KeyCode::Char('e') => Motion::WordEndBackward { big: false },
                KeyCode::Char('E') => Motion::WordEndBackward { big: true },
                KeyCode::Char('_') => Motion::LastNonBlank,
                KeyCode::Char('j') | KeyCode::Down => Motion::DisplayDown,
                KeyCode::Char('k') | KeyCode::Up => Motion::DisplayUp,
                _ => return Parsed::Invalid,
            },
            _ => return Parsed::Invalid,
        },
        _ => return Parsed::Invalid,
    };
    Parsed::Done(found)
}

fn object(cursor: &mut Cursor) -> Parsed<Option<TextObject>> {
    let Some(&key) = cursor.peek() else {
        return Parsed::Pending;
    };
    let around = match plain_char(&key) {
        Some('i') => false,
        Some('a') => true,
        _ => return Parsed::Done(None),
    };
    cursor.index += 1;
    let key = next_or_pending!(cursor);
    match plain_char(key).and_then(ObjectKind::from_key) {
        Some(kind) => Parsed::Done(Some(TextObject { kind, around })),
        None => Parsed::Invalid,
    }
}

fn operator(c: char) -> Option<Operator> {
    Some(match c {
        'd' => Operator::Delete,
        'c' => Operator::Change,
        'y' => Operator::Yank,
        '>' => Operator::Indent,
        '<' => Operator::Outdent,
        _ => return None,
    })
}

fn g_operator(c: char) -> Option<Operator> {
    Some(match c {
        'u' => Operator::Lower,
        'U' => Operator::Upper,
        '~' => Operator::ToggleCase,
        _ => return None,
    })
}

fn operate(
    cursor: &mut Cursor,
    operator: Operator,
    doubled: char,
) -> Parsed<(usize, bool, Action)> {
    let count = cursor.count();
    let Some(&key) = cursor.peek() else {
        return Parsed::Pending;
    };
    let explicit = count.is_some();
    let count = count.unwrap_or(1);
    if plain_char(&key) == Some(doubled) {
        cursor.index += 1;
        return Parsed::Done((count, explicit, Action::Operate(operator, Target::Lines)));
    }
    if plain_char(&key) == Some('s') {
        cursor.index += 1;
        return Parsed::Done((count, explicit, Action::OperateToJump(operator)));
    }
    match object(cursor) {
        Parsed::Done(Some(object)) => {
            return Parsed::Done((
                count,
                explicit,
                Action::Operate(operator, Target::Object(object)),
            ))
        }
        Parsed::Done(None) => {}
        Parsed::Pending => return Parsed::Pending,
        Parsed::Invalid => return Parsed::Invalid,
    }
    match motion(cursor) {
        Parsed::Done(motion) => Parsed::Done((
            count,
            explicit,
            Action::Operate(operator, Target::Motion(motion)),
        )),
        Parsed::Pending => Parsed::Pending,
        Parsed::Invalid => Parsed::Invalid,
    }
}

pub fn parse(keys: &[KeyEvent]) -> Parsed<Command> {
    let mut cursor = Cursor { keys, index: 0 };
    let first_count = cursor.count();
    let Some(&key) = cursor.peek() else {
        return Parsed::Pending;
    };
    let mut count = first_count.unwrap_or(1);
    let mut explicit = first_count.is_some();
    let build = |count: usize, explicit: bool, action: Action| {
        Parsed::Done(Command {
            count,
            explicit_count: explicit,
            action,
        })
    };
    if ctrl(&key) {
        let action = match key.code {
            KeyCode::Char('r') => Action::Redo,
            KeyCode::Char('e') => Action::Scroll(Scroll::LineDown),
            KeyCode::Char('y') => Action::Scroll(Scroll::LineUp),
            KeyCode::Char('d') => Action::Scroll(Scroll::HalfDown),
            KeyCode::Char('u') => Action::Scroll(Scroll::HalfUp),
            KeyCode::Char('f') => Action::Scroll(Scroll::PageDown),
            KeyCode::Char('b') => Action::Scroll(Scroll::PageUp),
            _ => return Parsed::Invalid,
        };
        return build(count, explicit, action);
    }
    let simple = match key.code {
        KeyCode::PageDown => Some(Action::Scroll(Scroll::PageDown)),
        KeyCode::PageUp => Some(Action::Scroll(Scroll::PageUp)),
        KeyCode::Delete => Some(Action::Operate(
            Operator::Delete,
            Target::Chars { before: false },
        )),
        KeyCode::Insert => Some(Action::Insert(InsertAt::Before)),
        KeyCode::Char(c) if plain_char(&key).is_some() => match c {
            'i' => Some(Action::Insert(InsertAt::Before)),
            'a' => Some(Action::Insert(InsertAt::After)),
            'I' => Some(Action::Insert(InsertAt::LineStart)),
            'A' => Some(Action::Insert(InsertAt::LineEnd)),
            'o' => Some(Action::Insert(InsertAt::Below)),
            'O' => Some(Action::Insert(InsertAt::Above)),
            'x' => Some(Action::Operate(
                Operator::Delete,
                Target::Chars { before: false },
            )),
            'X' => Some(Action::Operate(
                Operator::Delete,
                Target::Chars { before: true },
            )),
            's' => Some(Action::Jump),
            'S' => Some(Action::Operate(Operator::Change, Target::Lines)),
            'C' => Some(Action::Operate(
                Operator::Change,
                Target::Motion(Motion::LineEnd),
            )),
            'D' => Some(Action::Operate(
                Operator::Delete,
                Target::Motion(Motion::LineEnd),
            )),
            'Y' => Some(Action::Operate(Operator::Yank, Target::Lines)),
            'p' => Some(Action::Paste { before: false }),
            'P' => Some(Action::Paste { before: true }),
            '~' => Some(Action::ToggleCaseChar),
            'J' => Some(Action::Join),
            'u' => Some(Action::Undo),
            '.' => Some(Action::Repeat),
            'v' => Some(Action::Visual { line: false }),
            'V' => Some(Action::Visual { line: true }),
            '/' => Some(Action::Search { forward: true }),
            '?' => Some(Action::Search { forward: false }),
            ':' => Some(Action::CommandLine),
            ' ' => Some(Action::Leader),
            'K' => Some(Action::Hover),
            _ => None,
        },
        _ => None,
    };
    if let Some(action) = simple {
        return build(count, explicit, action);
    }
    if let Some(c) = plain_char(&key) {
        if let Some(op) = operator(c) {
            cursor.index += 1;
            return match operate(&mut cursor, op, c) {
                Parsed::Done((inner, inner_explicit, action)) => build(
                    count.saturating_mul(inner).min(9999),
                    explicit || inner_explicit,
                    action,
                ),
                Parsed::Pending => Parsed::Pending,
                Parsed::Invalid => Parsed::Invalid,
            };
        }
        match c {
            'r' => {
                cursor.index += 1;
                let target = next_or_pending!(cursor);
                return match (plain_char(target), target.code) {
                    (Some(ch), _) => build(count, explicit, Action::Replace(ch)),
                    (None, KeyCode::Enter) => build(count, explicit, Action::Replace('\n')),
                    _ => Parsed::Invalid,
                };
            }
            'm' | 'q' | '@' => {
                cursor.index += 1;
                let name = plain_char(next_or_pending!(cursor));
                let action = match (c, name) {
                    ('m', Some(name)) if name.is_ascii_lowercase() => Action::SetMark(name),
                    ('q', Some(name)) if name.is_ascii_alphabetic() => Action::RecordMacro(name),
                    ('@', Some(name)) if name.is_ascii_alphabetic() || name == '@' => {
                        Action::PlayMacro(name)
                    }
                    _ => return Parsed::Invalid,
                };
                return build(count, explicit, action);
            }
            'Z' => {
                cursor.index += 1;
                return match plain_char(next_or_pending!(cursor)) {
                    Some('Z') => build(count, explicit, Action::SaveAndClose),
                    Some('Q') => build(count, explicit, Action::CloseWithoutSaving),
                    _ => Parsed::Invalid,
                };
            }
            'z' => {
                cursor.index += 1;
                let action = match next_or_pending!(cursor).code {
                    KeyCode::Char('t') | KeyCode::Enter => Action::Scroll(Scroll::CursorTop),
                    KeyCode::Char('z') | KeyCode::Char('.') => Action::Scroll(Scroll::CursorCenter),
                    KeyCode::Char('b') | KeyCode::Char('-') => Action::Scroll(Scroll::CursorBottom),
                    KeyCode::Char('a') => Action::Fold(FoldCommand::Toggle),
                    KeyCode::Char('o') => Action::Fold(FoldCommand::Open),
                    KeyCode::Char('c') => Action::Fold(FoldCommand::Close),
                    KeyCode::Char('M') => Action::Fold(FoldCommand::CloseAll),
                    KeyCode::Char('R') => Action::Fold(FoldCommand::OpenAll),
                    _ => return Parsed::Invalid,
                };
                return build(count, explicit, action);
            }
            'g' => {
                if let Some(op) = keys
                    .get(cursor.index + 1)
                    .and_then(plain_char)
                    .and_then(g_operator)
                {
                    cursor.index += 2;
                    let doubled = plain_char(&keys[cursor.index - 1]).unwrap_or('g');
                    return match operate(&mut cursor, op, doubled) {
                        Parsed::Done((inner, inner_explicit, action)) => build(
                            count.saturating_mul(inner).min(9999),
                            explicit || inner_explicit,
                            action,
                        ),
                        Parsed::Pending => Parsed::Pending,
                        Parsed::Invalid => Parsed::Invalid,
                    };
                }
                if keys.len() == cursor.index + 1 {
                    return Parsed::Pending;
                }
            }
            _ => {}
        }
    }
    match motion(&mut cursor) {
        Parsed::Done(motion) => {
            if motion == Motion::FileEnd || motion == Motion::FileStart {
                explicit = first_count.is_some();
            }
            count = count.max(1);
            build(count, explicit, Action::Move(motion))
        }
        Parsed::Pending => Parsed::Pending,
        Parsed::Invalid => Parsed::Invalid,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualAction {
    Move(Motion),
    Select(TextObject),
    Operate(Operator),
    SwapEnds,
    Paste,
    Replace(char),
    Join,
    Switch { line: bool },
    Exit,
    Search { forward: bool },
    Jump,
    CommandLine,
}

pub fn parse_visual(keys: &[KeyEvent]) -> Parsed<(usize, bool, VisualAction)> {
    let mut cursor = Cursor { keys, index: 0 };
    let count = cursor.count();
    let explicit = count.is_some();
    let count = count.unwrap_or(1);
    let Some(&key) = cursor.peek() else {
        return Parsed::Pending;
    };
    if matches!(key.code, KeyCode::Esc) || (ctrl(&key) && key.code == KeyCode::Char('c')) {
        return Parsed::Done((count, explicit, VisualAction::Exit));
    }
    let action = match plain_char(&key) {
        Some('d') | Some('x') => Some(VisualAction::Operate(Operator::Delete)),
        Some('X') | Some('D') => Some(VisualAction::Operate(Operator::Delete)),
        Some('s') => Some(VisualAction::Jump),
        Some('c') => Some(VisualAction::Operate(Operator::Change)),
        Some('y') => Some(VisualAction::Operate(Operator::Yank)),
        Some('>') => Some(VisualAction::Operate(Operator::Indent)),
        Some('<') => Some(VisualAction::Operate(Operator::Outdent)),
        Some('u') => Some(VisualAction::Operate(Operator::Lower)),
        Some('U') => Some(VisualAction::Operate(Operator::Upper)),
        Some('~') => Some(VisualAction::Operate(Operator::ToggleCase)),
        Some('o') => Some(VisualAction::SwapEnds),
        Some('p') | Some('P') => Some(VisualAction::Paste),
        Some('J') => Some(VisualAction::Join),
        Some('v') => Some(VisualAction::Switch { line: false }),
        Some('V') => Some(VisualAction::Switch { line: true }),
        Some(':') => Some(VisualAction::CommandLine),
        Some('/') => Some(VisualAction::Search { forward: true }),
        Some('?') => Some(VisualAction::Search { forward: false }),
        _ => None,
    };
    if let Some(action) = action {
        return Parsed::Done((count, explicit, action));
    }
    if plain_char(&key) == Some('r') {
        cursor.index += 1;
        return match plain_char(next_or_pending!(cursor)) {
            Some(ch) => Parsed::Done((count, explicit, VisualAction::Replace(ch))),
            None => Parsed::Invalid,
        };
    }
    match object(&mut cursor) {
        Parsed::Done(Some(object)) => {
            return Parsed::Done((count, explicit, VisualAction::Select(object)))
        }
        Parsed::Done(None) => {}
        Parsed::Pending => return Parsed::Pending,
        Parsed::Invalid => return Parsed::Invalid,
    }
    match motion(&mut cursor) {
        Parsed::Done(motion) => Parsed::Done((count, explicit, VisualAction::Move(motion))),
        Parsed::Pending => Parsed::Pending,
        Parsed::Invalid => Parsed::Invalid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> Vec<KeyEvent> {
        text.chars()
            .map(|c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE))
            .collect()
    }

    fn done(text: &str) -> Command {
        match parse(&keys(text)) {
            Parsed::Done(command) => command,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn parses_counts_operators_and_objects() {
        assert_eq!(done("3j").action, Action::Move(Motion::Down));
        assert_eq!(done("3j").count, 3);
        assert_eq!(done("2d3w").count, 6);
        assert_eq!(
            done("dd").action,
            Action::Operate(Operator::Delete, Target::Lines)
        );
        assert_eq!(
            done("ci\"").action,
            Action::Operate(
                Operator::Change,
                Target::Object(TextObject {
                    kind: ObjectKind::Quote('"'),
                    around: false
                })
            )
        );
        assert_eq!(
            done("gUiw").action,
            Action::Operate(
                Operator::Upper,
                Target::Object(TextObject {
                    kind: ObjectKind::Word { big: false },
                    around: false
                })
            )
        );
        assert_eq!(
            done("gUU").action,
            Action::Operate(Operator::Upper, Target::Lines)
        );
        assert_eq!(
            done("dt,").action,
            Action::Operate(
                Operator::Delete,
                Target::Motion(Motion::Find {
                    target: ',',
                    forward: true,
                    till: true
                })
            )
        );
        assert_eq!(done("0").action, Action::Move(Motion::LineStart));
        assert_eq!(done("10G").count, 10);
        assert!(done("10G").explicit_count);
        assert!(!done("G").explicit_count);
        assert_eq!(done("gg").action, Action::Move(Motion::FileStart));
        assert_eq!(done("rx").action, Action::Replace('x'));
    }

    #[test]
    fn waits_for_more_keys_or_rejects() {
        assert_eq!(parse(&keys("d")), Parsed::Pending);
        assert_eq!(parse(&keys("2d")), Parsed::Pending);
        assert_eq!(parse(&keys("di")), Parsed::Pending);
        assert_eq!(parse(&keys("g")), Parsed::Pending);
        assert_eq!(parse(&keys("f")), Parsed::Pending);
        assert_eq!(parse(&keys("dq")), Parsed::Invalid);
        assert_eq!(parse(&keys("q")), Parsed::Pending);
        assert_eq!(parse(&keys("q1")), Parsed::Invalid);
    }
}
