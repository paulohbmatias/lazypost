use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{Editor, EditorMode, Event, Host, Pos};

#[derive(Default)]
struct FakeHost {
    clipboard: Option<String>,
}

impl Host for FakeHost {
    fn read_clipboard(&mut self) -> Option<String> {
        self.clipboard.clone()
    }

    fn write_clipboard(&mut self, text: &str) {
        self.clipboard = Some(text.to_string());
    }
}

fn parse_keys(notation: &str) -> Vec<KeyEvent> {
    let mut keys = Vec::new();
    let mut chars = notation.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' && chars.peek().is_some_and(|n| n.is_ascii_alphabetic()) {
            let name: String = chars.by_ref().take_while(|c| *c != '>').collect();
            let key = match name.as_str() {
                "Esc" => KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
                "CR" => KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
                "BS" => KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
                "Tab" => KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
                "lt" => KeyEvent::new(KeyCode::Char('<'), KeyModifiers::NONE),
                other => {
                    let letter = other
                        .strip_prefix("C-")
                        .and_then(|l| l.chars().next())
                        .unwrap_or_else(|| panic!("unknown key <{other}>"));
                    KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)
                }
            };
            keys.push(key);
        } else {
            keys.push(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
    }
    keys
}

struct Session {
    editor: Editor,
    host: FakeHost,
    events: Vec<Event>,
}

impl Session {
    fn new(text: &str) -> Session {
        let editor = Editor::new(
            Path::new("request.yaml"),
            text,
            Box::new(|text| {
                serde_yaml::from_str::<serde_yaml::Value>(text)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }),
        );
        editor.view().resize(10, 80);
        Session {
            editor,
            host: FakeHost::default(),
            events: Vec::new(),
        }
    }

    fn keys(&mut self, notation: &str) -> &mut Session {
        for key in parse_keys(notation) {
            let event = self.editor.handle(key, &mut self.host);
            if event != Event::None {
                self.events.push(event);
            }
        }
        self
    }

    fn text(&self) -> String {
        self.editor.text()
    }

    fn cursor(&self) -> (usize, usize) {
        let Pos { row, col } = self.editor.cursor();
        (row, col)
    }
}

fn after(text: &str, keys: &str) -> String {
    Session::new(text).keys(keys).text()
}

#[test]
fn moves_with_counts_and_motions() {
    let mut s = Session::new("name: Login\nmethod: POST\nurl: '{{base}}/login'\n");
    s.keys("2j");
    assert_eq!(s.cursor(), (2, 0));
    s.keys("w");
    assert_eq!(s.cursor(), (2, 3));
    s.keys("$");
    assert_eq!(s.cursor(), (2, 20));
    s.keys("k");
    assert_eq!(s.cursor(), (1, 11));
    s.keys("gg0fL");
    assert_eq!(s.cursor(), (0, 6));
    s.keys("G");
    assert_eq!(s.cursor(), (2, 0));
    s.keys("2G");
    assert_eq!(s.cursor(), (1, 0));
}

#[test]
fn operators_with_motions_and_objects() {
    assert_eq!(after("method: GET\n", "wwcwPOST<Esc>"), "method: POST\n");
    assert_eq!(after("method: GET\n", "wcw =<Esc>"), "method = GET\n");
    assert_eq!(
        after("url: '{{base}}/x'\n", "fbci'https://api<Esc>"),
        "url: 'https://api'\n"
    );
    assert_eq!(after("a b c\n", "dw"), "b c\n");
    assert_eq!(after("one two\nthree\n", "wdw"), "one \nthree\n");
    assert_eq!(after("a\nb\nc\nd\n", "j2dd"), "a\nd\n");
    assert_eq!(after("key: value # note\n", "dt#"), "# note\n");
    assert_eq!(after("hello world\n", "D"), "\n");
    assert_eq!(after("hello world\n", "wC!<Esc>"), "hello !\n");
    assert_eq!(after("tags: [a, b]\n", "f[di["), "tags: []\n");
    assert_eq!(after("x\n", "yyp"), "x\nx\n");
    assert_eq!(after("abc\n", "xp"), "bac\n");
    assert_eq!(after("ab\ncd\n", "J"), "ab cd\n");
    assert_eq!(after("name\n", "gUiw"), "NAME\n");
    assert_eq!(after("abc\n", "~~"), "ABc\n");
    assert_eq!(after("abc\n", "r-"), "-bc\n");
}

#[test]
fn indent_and_paragraph_operators() {
    assert_eq!(after("a\nb\n", ">j"), "  a\n  b\n");
    assert_eq!(after("    a\n", "<lt><lt>"), "  a\n");
    assert_eq!(after("a\nb\n\nc\n", "d}"), "\nc\n");
}

#[test]
fn insert_mode_keeps_yaml_indentation() {
    assert_eq!(
        after("headers:\n", "A<CR>Accept: json<Esc>"),
        "headers:\n  Accept: json\n"
    );
    assert_eq!(
        after("body:\n  json:\n", "jo  name: x<Esc>"),
        "body:\n  json:\n      name: x\n"
    );
    assert_eq!(after("query:\n", "o<Esc>"), "query:\n\n");
    assert_eq!(after("  a: 1\n", "o<BS>b: 2<Esc>"), "  a: 1\nb: 2\n");
    assert_eq!(
        after("vars:\n  - key: a\n", "jA<CR>value: 1<Esc>"),
        "vars:\n  - key: a\n  value: 1\n"
    );
    assert_eq!(after("x\n", "Aa b<C-w>c<Esc>"), "xa c\n");
    assert_eq!(after("ab\n", "A<BS><BS><BS>z<Esc>"), "z\n");
}

#[test]
fn undo_redo_and_repeat() {
    let mut s = Session::new("a b c d\n");
    s.keys("dw");
    assert_eq!(s.text(), "b c d\n");
    s.keys("..");
    assert_eq!(s.text(), "d\n");
    s.keys("u");
    assert_eq!(s.text(), "c d\n");
    s.keys("uu");
    assert_eq!(s.text(), "a b c d\n");
    s.keys("<C-r>");
    assert_eq!(s.text(), "b c d\n");
    s.keys("ciwX<Esc>w.");
    assert_eq!(s.text(), "X X d\n");
    s.keys("u");
    assert_eq!(s.text(), "X c d\n");
    s.keys("u");
    assert!(
        s.events.is_empty()
            || !s
                .events
                .contains(&Event::Message("already at oldest change".into()))
    );
}

#[test]
fn insert_session_is_one_undo_step() {
    let mut s = Session::new("\n");
    s.keys("iname: x<CR>url: y<Esc>");
    assert_eq!(s.text(), "name: x\nurl: y\n");
    s.keys("u");
    assert_eq!(s.text(), "\n");
}

#[test]
fn visual_mode() {
    assert_eq!(after("hello world\n", "vex"), " world\n");
    assert_eq!(after("a\nb\nc\n", "Vjd"), "c\n");
    assert_eq!(after("a\nb\n", "Vj>"), "  a\n  b\n");
    assert_eq!(after("say \"hi there\"\n", "fhvi\"U"), "say \"HI THERE\"\n");
    assert_eq!(after("one two\n", "yiwwviwp"), "one one\n");
    let mut s = Session::new("abc\n");
    s.keys("vl");
    assert_eq!(s.editor.mode(), EditorMode::Visual { line: false });
    s.keys("<Esc>");
    assert_eq!(s.editor.mode(), EditorMode::Normal);
}

#[test]
fn yank_and_delete_use_the_clipboard() {
    let mut s = Session::new("token: abc\n");
    s.keys("Wyiw");
    assert_eq!(s.host.clipboard.as_deref(), Some("abc"));
    s.host.clipboard = Some("from outside\n".into());
    s.keys("p");
    assert_eq!(s.text(), "token: abc\nfrom outside\n");
}

#[test]
fn search_moves_and_wraps() {
    let mut s = Session::new("a: 1\nb: token\nc: token\n");
    assert_eq!(s.editor.search("token", true), Event::None);
    assert_eq!(s.cursor(), (1, 3));
    s.keys("n");
    assert_eq!(s.cursor(), (2, 3));
    s.keys("n");
    assert_eq!(s.cursor(), (1, 3));
    s.keys("N");
    assert_eq!(s.cursor(), (2, 3));
    assert_eq!(
        s.editor.search("nope", true),
        Event::Message("pattern not found: nope".into())
    );
}

#[test]
fn events_for_the_host() {
    let mut s = Session::new("x\n");
    s.keys(":");
    s.keys("ZZ");
    s.keys("ZQ");
    s.keys("/");
    s.keys(" ");
    s.keys("ix<C-s>");
    assert_eq!(
        s.events,
        [
            Event::CommandLine,
            Event::SaveAndClose,
            Event::Close { force: true },
            Event::Search { forward: true },
            Event::Leader,
            Event::Save
        ]
    );
    assert_eq!(s.editor.mode(), EditorMode::Normal);
}

#[test]
fn tracks_modification_and_validation() {
    let mut s = Session::new("a: 1\n");
    assert!(!s.editor.is_modified());
    assert!(s.editor.diagnostic().is_ok());
    s.keys("A: [<Esc>");
    assert!(s.editor.is_modified());
    assert!(s.editor.diagnostic().is_err());
    s.keys("u");
    assert!(!s.editor.is_modified());
    s.editor.mark_saved();
    assert!(s.editor.reload("b: 2\n"));
    assert_eq!(s.text(), "b: 2\n");
}

#[test]
fn pasted_text_is_inserted_verbatim() {
    let mut s = Session::new("headers:\n");
    s.keys("A<CR>");
    s.editor.paste_text("Accept: json\n  X-Id: 1");
    s.keys("<Esc>");
    assert_eq!(s.text(), "headers:\n  Accept: json\n  X-Id: 1\n");
}

#[test]
fn scrolling_keeps_the_cursor_visible() {
    let text: String = (0..100).map(|i| format!("line{i}\n")).collect();
    let mut s = Session::new(&text);
    s.keys("<C-d>");
    assert_eq!(s.cursor(), (9, 0));
    assert_eq!(s.editor.view().top(), 5);
    s.keys("G");
    assert_eq!(s.editor.view().top(), 90);
    s.keys("gg");
    assert_eq!(s.editor.view().top(), 0);
    s.keys("50Gzz");
    assert_eq!(s.editor.view().top(), 44);
}

fn reader(text: &str) -> Session {
    let editor = Editor::reader(text);
    editor.view().resize(10, 20);
    Session {
        editor,
        host: FakeHost::default(),
        events: Vec::new(),
    }
}

const RESPONSE: &str = "{\n  \"token\": \"abcdefghijklmnopqrstuvwxyz0123456789\",\n  \"user\": {\n    \"id\": 7,\n    \"name\": \"Ana\"\n  },\n  \"ok\": true\n}";

#[test]
fn reader_moves_and_copies_but_never_changes_the_text() {
    let mut s = reader(RESPONSE);
    let original = s.text();
    s.keys("jf:wyi\"");
    assert_eq!(
        s.host.clipboard.as_deref(),
        Some("abcdefghijklmnopqrstuvwxyz0123456789")
    );
    s.keys("ddxp");
    assert_eq!(s.text(), original);
    assert!(s
        .events
        .iter()
        .any(|event| matches!(event, Event::Unhandled(keys) if keys.len() == 2)));
    s.keys("vjy");
    assert!(s.host.clipboard.as_deref().unwrap().contains("\"user\""));
    s.keys("Vd");
    assert_eq!(s.text(), original);
    assert!(s
        .events
        .contains(&Event::Message("read-only: only y copies here".into())));
}

#[test]
fn reader_passes_app_keys_through() {
    let mut s = reader(RESPONSE);
    s.keys("r<CR>Hyc");
    let passed: Vec<Vec<char>> = s
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Unhandled(keys) => Some(
                keys.iter()
                    .filter_map(|key| match key.code {
                        KeyCode::Char(c) => Some(c),
                        KeyCode::Enter => Some('⏎'),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(
        passed,
        vec![vec!['r'], vec!['⏎'], vec!['H'], vec!['y', 'c']]
    );
}

#[test]
fn folds_hide_blocks_and_yank_them_whole() {
    let mut s = reader(RESPONSE);
    s.keys("2jza");
    assert_eq!(s.editor.closed_fold_at(2).map(|fold| fold.end), Some(5));
    s.keys("j");
    assert_eq!(s.cursor(), (6, 0));
    s.keys("kyy");
    assert_eq!(
        s.host.clipboard.as_deref(),
        Some("  \"user\": {\n    \"id\": 7,\n    \"name\": \"Ana\"\n  },\n")
    );
    s.keys("zR");
    assert!(s.editor.closed_fold_at(2).is_none());
    s.keys("zMj");
    assert_eq!(s.cursor(), (0, 0));
    s.keys("/Ana<CR>");
    s.editor.search("Ana", true);
    assert_eq!(s.cursor().0, 4);
    assert!(s.editor.closed_fold_at(0).is_none());
}

#[test]
fn gj_and_gk_move_through_wrapped_lines() {
    let mut s = reader(RESPONSE);
    s.editor.set_wrap(true);
    s.editor.fit(10, 20);
    s.keys("jgj");
    assert_eq!(s.cursor(), (1, 20));
    s.keys("gj");
    assert_eq!(s.cursor(), (1, 40));
    s.keys("gj");
    assert_eq!(s.cursor().0, 2);
    s.keys("gkgk");
    assert_eq!(s.cursor(), (1, 20));
}

#[test]
fn k_shows_the_value_under_the_cursor() {
    let mut s = reader(RESPONSE);
    s.keys("jK");
    assert!(s
        .events
        .contains(&Event::Hover("abcdefghijklmnopqrstuvwxyz0123456789".into())));
    s.keys("jK");
    assert!(s.events.contains(&Event::Hover(
        "{\n  \"id\": 7,\n  \"name\": \"Ana\"\n}".into()
    )));
}

#[test]
fn the_editor_folds_yaml_too() {
    let mut s = Session::new("name: a\nheaders:\n  X: 1\n  Y: 2\nmethod: GET\n");
    s.keys("jzaj");
    assert_eq!(s.cursor(), (4, 0));
    s.keys("kdd");
    assert_eq!(s.text(), "name: a\nmethod: GET\n");
}

#[test]
fn yanks_flash_the_copied_text_for_a_moment() {
    let mut s = reader(RESPONSE);
    s.keys("jf:wyi\"");
    let flash = s.editor.yanked().expect("the yank flashes");
    assert_eq!((flash.start.row, flash.end.row), (1, 1));
    assert_eq!(flash.end.col + 1 - flash.start.col, 36);
    s.keys("jyy");
    let flash = s.editor.yanked().expect("the line flashes");
    assert!(flash.linewise && flash.start.row == 2);
    std::thread::sleep(std::time::Duration::from_millis(450));
    assert!(s.editor.yanked().is_none());
}
