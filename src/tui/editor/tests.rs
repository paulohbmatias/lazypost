use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{Editor, EditorMode, Event, Host, Pos, Registers};

#[derive(Default)]
struct FakeHost {
    clipboard: Option<String>,
    registers: Registers,
}

impl Host for FakeHost {
    fn read_clipboard(&mut self) -> Option<String> {
        self.clipboard.clone()
    }

    fn write_clipboard(&mut self, text: &str) {
        self.clipboard = Some(text.to_string());
    }

    fn registers(&mut self) -> &mut Registers {
        &mut self.registers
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

fn labels(s: &Session) -> Vec<(char, usize, usize)> {
    let jump = s.editor.jump().expect("jump is active");
    (0..s.editor.lines().len())
        .flat_map(|row| jump.matches_in(row))
        .filter_map(|found| {
            found
                .label
                .map(|label| (label.key, found.start.row, found.start.col))
        })
        .collect()
}

#[test]
fn jumps_to_a_labeled_match() {
    let mut s = Session::new("token: one\nname: x\ntoken: two\nToken: end\n");
    s.keys("sto");
    assert_eq!(labels(&s), vec![('a', 2, 0), ('s', 3, 0)]);
    assert_eq!(s.editor.pending_keys(), "sto");
    s.keys("s");
    assert_eq!(s.cursor(), (3, 0));
    assert!(s.editor.is_idle());
    s.keys("ggsT<CR>");
    assert_eq!(s.cursor(), (3, 0));
    s.keys("ggstw<BS>ok<CR>");
    assert_eq!(s.cursor(), (2, 0));
    s.keys("ggsto<Esc>j");
    assert_eq!(s.cursor(), (1, 0));
    assert_eq!(s.text(), "token: one\nname: x\ntoken: two\nToken: end\n");
}

#[test]
fn jump_labels_never_continue_the_query() {
    let mut s = Session::new("x\nta\nts\ntD\n");
    s.keys("st");
    assert_eq!(labels(&s), vec![('f', 1, 0), ('g', 2, 0), ('h', 3, 0)]);
    s.keys("s<CR>");
    assert_eq!(s.cursor(), (2, 0));
}

#[test]
fn jump_reports_text_that_is_not_visible() {
    let mut s = Session::new(&format!("{}needle\n", "x\n".repeat(30)));
    s.keys("sn");
    assert_eq!(s.events, vec![Event::Message("not on screen: n".into())]);
    assert!(s.editor.is_idle());
}

#[test]
fn jump_only_reaches_visible_columns_and_wrapped_rows() {
    let line = format!("{}needle", "x".repeat(30));
    let mut s = Session::new(&line);
    s.editor.fit(3, 10);
    s.keys("sne");
    assert!(s.editor.jump().is_none());
    s.editor.set_wrap(true);
    s.editor.fit(4, 10);
    s.keys("snee<CR>");
    assert_eq!(s.cursor(), (0, 30));
}

#[test]
fn jump_label_stays_on_screen_at_the_right_edge() {
    let mut s = Session::new("x 23456 ab cd");
    s.editor.fit(3, 10);
    s.keys("sab");
    let jump = s.editor.jump().expect("jump is active");
    let label = jump.matches_in(0).next().and_then(|found| found.label);
    assert_eq!(label.map(|label| label.col), Some(9));
}

#[test]
fn jump_works_with_visual_mode_and_operators() {
    let mut s = Session::new("one two three four\n");
    s.keys("vsthr<CR>y");
    assert_eq!(s.host.clipboard.as_deref(), Some("one two t"));
    s.keys("0ystwo<CR>");
    assert_eq!(s.host.clipboard.as_deref(), Some("one "));
    s.keys("0dsthree<CR>");
    assert_eq!(s.text(), "three four\n");
    s.keys("u");
    assert_eq!(s.text(), "one two three four\n");
    s.keys("0csthree<CR>new <Esc>");
    assert_eq!(s.text(), "new three four\n");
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
    assert_eq!(s.editor.folds.closed_at(2).map(|fold| fold.end), Some(5));
    s.keys("j");
    assert_eq!(s.cursor(), (6, 0));
    s.keys("kyy");
    assert_eq!(
        s.host.clipboard.as_deref(),
        Some("  \"user\": {\n    \"id\": 7,\n    \"name\": \"Ana\"\n  },\n")
    );
    s.keys("zR");
    assert!(s.editor.folds.closed_at(2).is_none());
    s.keys("zMj");
    assert_eq!(s.cursor(), (0, 0));
    s.keys("/Ana<CR>");
    s.editor.search("Ana", true);
    assert_eq!(s.cursor().0, 4);
    assert!(s.editor.folds.closed_at(0).is_none());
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

#[test]
fn named_registers_keep_separate_texts() {
    assert_eq!(
        after("a\nb\nc\n", "\"ayyj\"byyG\"ap\"bp"),
        "a\nb\nc\na\nb\n"
    );
    assert_eq!(after("a\nb\n", "\"ayyj\"AyyG\"ap"), "a\nb\na\nb\n");
    assert_eq!(after("one two\n", "yiwwdiw\"0p"), "one one\n");
    assert_eq!(after("a\nb\nc\n", "yyj\"_ddp"), "a\nc\na\n");
    assert_eq!(after("ab\n", "v\"xy$3\"xp"), "abaaa\n");
}

#[test]
fn marks_follow_the_text() {
    let mut s = Session::new("a: 1\nb: 22\nc: 3\nd: 4\n");
    s.keys("jllmaggOnew: 0<Esc>G'a");
    assert_eq!(s.cursor(), (2, 0));
    s.keys("G`a");
    assert_eq!(s.cursor(), (2, 2));
    s.keys("``");
    assert_eq!(s.cursor(), (4, 0));
    s.keys("d'a");
    assert_eq!(s.text(), "new: 0\na: 1\n");
    s.keys("'z");
    assert_eq!(
        s.events.last(),
        Some(&Event::Message("mark z is not set".into()))
    );
}

#[test]
fn macros_repeat_and_stop_at_the_end() {
    let mut s = Session::new("a\nb\nc\nd\n");
    s.keys("qqI- <Esc>jq");
    assert!(s.editor.recording_macro().is_none());
    s.keys("50@q");
    assert_eq!(s.text(), "- a\n- b\n- c\n- d\n");
    s.keys("u");
    assert_eq!(s.text(), "- a\nb\nc\nd\n");
    s.keys("2G@q@@");
    assert_eq!(s.text(), "- a\n- b\n- c\nd\n");
}

#[test]
fn macros_include_searches_and_substitutions() {
    let mut s = Session::new("x 1\ny\nx 2\ny\nx 3\n");
    s.keys("qa/");
    s.editor.search("y", true);
    s.keys(":");
    s.editor.substitute("s/y/z/").unwrap().unwrap();
    s.keys("q@a");
    assert_eq!(s.text(), "x 1\nz\nx 2\nz\nx 3\n");
    s.keys("qb@bq@b");
    assert_eq!(s.text(), "x 1\nz\nx 2\nz\nx 3\n");
}

fn substituted(text: &str, keys: &str, command: &str) -> (String, Result<String, String>) {
    let mut s = Session::new(text);
    s.keys(keys);
    let result = s.editor.substitute(command).expect("a substitution");
    (s.text(), result)
}

#[test]
fn substitutes_text_in_ranges() {
    let text = "a a\na a\na a\n";
    let run = |keys: &str, command: &str| substituted(text, keys, command).0;
    assert_eq!(run("", "s/a/b/"), "b a\na a\na a\n");
    assert_eq!(run("", "%s/a/b/g"), "b b\nb b\nb b\n");
    assert_eq!(run("", "2,$s/A/b/i"), "a a\nb a\nb a\n");
    assert_eq!(run("Vj:", "'<,'>s/a$/c/"), "a c\na c\na a\n");
    assert_eq!(run("", r"s#(a) (a)#\2/\1&\n-#"), "a/aa a\n-\na a\na a\n");
    assert_eq!(run("", r"s/ /\//"), "a/a\na a\na a\n");
    let (unchanged, count) = substituted(text, "", "%s/a//gn");
    assert_eq!(unchanged, text);
    assert_eq!(count.unwrap(), "6 matches on 3 lines");
    assert!(substituted(text, "", "s/x/y/").1.is_err());
    assert!(substituted(text, "", "s/(/y/").1.is_err());
    assert!(substituted(text, "", "s/a/b/c").1.is_err());
    let mut s = Session::new(text);
    assert!(s.editor.substitute("set wrap").is_none());
    s.editor.substitute("%s/a/b/g").unwrap().unwrap();
    s.keys("u");
    assert_eq!(s.text(), text);
}
