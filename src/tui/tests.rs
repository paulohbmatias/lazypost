use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::Terminal;

use super::app::App;
use super::mode::{Mode, Overlay};
use super::pane::{Focus, RequestTab};
use super::render;
use crate::workspace::scaffold;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Harness {
    app: App,
    terminal: Terminal<TestBackend>,
    root: PathBuf,
}

impl Harness {
    fn new() -> Harness {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("lazypost-test-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        scaffold(&root).unwrap();
        let mut app = App::new(&root);
        app.settings_path = Some(root.join(".settings").join("config.yaml"));
        app.clipboard = crate::tui::clipboard::Clipboard::internal();
        Harness {
            app,
            terminal: Terminal::new(TestBackend::new(120, 36)).unwrap(),
            root,
        }
    }

    fn keys(&mut self, keys: &str) -> &mut Harness {
        for c in keys.chars() {
            self.press(KeyCode::Char(c), KeyModifiers::NONE);
        }
        self
    }

    fn press(&mut self, code: KeyCode, modifiers: KeyModifiers) -> &mut Harness {
        self.app
            .handle_keys(&[KeyEvent::new(code, modifiers)], Duration::ZERO);
        self
    }

    fn screen(&mut self) -> String {
        let app = &self.app;
        self.terminal
            .draw(|frame| render::draw(frame, app))
            .unwrap();
        let buffer = self.terminal.backend().buffer();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn snapshot(&mut self, name: &str) {
        let Some(dir) = std::env::var_os("LAZYPOST_SNAPSHOTS") else {
            return;
        };
        self.screen();
        let html = super::snapshot::to_html(self.terminal.backend().buffer(), name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(PathBuf::from(dir).join(format!("{name}.html")), html).unwrap();
    }

    fn selected(&self) -> String {
        self.app
            .workspace
            .relative(self.app.selected.as_ref().unwrap())
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn renders_explorer_and_selected_request() {
    let mut h = Harness::new();
    let screen = h.screen();
    if std::env::var_os("LAZYPOST_PRINT").is_some() {
        println!("{screen}");
    }
    assert!(screen.contains("httpbin demo"));
    assert!(screen.contains("▾ 01-basics"));
    assert!(screen.contains("POST Post form"));
    assert!(screen.contains("NORMAL"));
    assert!(screen.contains(" dev "));
    assert_eq!(h.selected(), "01-basics/form.yaml");
}

#[test]
fn vim_motions_move_through_the_tree() {
    let mut h = Harness::new();
    h.keys("j");
    assert_eq!(h.selected(), "01-basics/get.yaml");
    h.keys("G");
    assert_eq!(h.selected(), "03-misc/teapot.yaml");
    h.keys("gg");
    assert_eq!(h.app.tree.cursor, 0);
    h.keys("3j");
    assert_eq!(h.selected(), "01-basics/post-json.yaml");
}

#[test]
fn folders_fold_and_unfold() {
    let mut h = Harness::new();
    let before = h.app.rows().len();
    h.keys("gg").keys("h");
    assert_eq!(h.app.rows().len(), before - 3);
    h.keys("zR");
    assert_eq!(h.app.rows().len(), before);
    h.keys("zM");
    assert_eq!(h.app.rows().len(), 3);
}

#[test]
fn leader_shows_which_key_and_runs_actions() {
    let mut h = Harness::new();
    h.keys(" ");
    let screen = h.screen();
    if std::env::var_os("LAZYPOST_PRINT").is_some() {
        println!("{screen}");
    }
    assert!(screen.contains("<leader> leader"));
    assert!(screen.contains("select environment"));
    h.keys("s");
    assert!(matches!(h.app.overlay, Some(Overlay::Picker(_))));
    h.keys("prod").press(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(h.app.env_name(), Some("prod"));
}

#[test]
fn fuzzy_finder_selects_request() {
    let mut h = Harness::new();
    h.keys("  ").keys("teapot");
    let screen = h.screen();
    assert!(screen.contains("Find request"));
    assert!(screen.contains("I'm a teapot"));
    h.press(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(h.selected(), "03-misc/teapot.yaml");
    assert_eq!(h.app.focus, Focus::Request);
}

#[test]
fn preview_resolves_variables() {
    let mut h = Harness::new();
    h.keys("j")
        .press(KeyCode::Char('l'), KeyModifiers::CONTROL)
        .keys("]]");
    assert_eq!(h.app.request.tab, RequestTab::Preview);
    let screen = h.screen();
    if std::env::var_os("LAZYPOST_PRINT").is_some() {
        println!("{screen}");
    }
    assert!(screen.contains("GET https://httpbin.org/get?page=1&trace="));
}

#[test]
fn command_line_sets_variables_and_search_highlights() {
    let mut h = Harness::new();
    h.keys(":set token abc")
        .press(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(
        h.app.state.vars.get("token").map(String::as_str),
        Some("abc")
    );
    h.keys("/login").press(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(h.selected(), "02-auth/01-login.yaml");
    h.keys(":nope").press(KeyCode::Enter, KeyModifiers::NONE);
    assert!(h.screen().contains("unknown command: nope"));
}

#[test]
fn help_lists_every_keymap() {
    let mut h = Harness::new();
    h.keys("?");
    let screen = h.screen();
    assert!(screen.contains("Help"));
    assert!(screen.contains("Global"));
    h.keys("q");
    assert!(h.app.overlay.is_none());
    assert!(!h.app.should_quit);
}

#[test]
fn the_help_key_on_the_screen_is_the_one_that_works() {
    let mut h = Harness::new();
    assert!(!h.screen().contains("space ? help"));
    h.press(KeyCode::Char('k'), KeyModifiers::CONTROL);
    assert!(h.screen().contains("space ? help"));
    h.keys("?");
    let screen = h.screen();
    assert!(screen.trim_end().ends_with("\n?"), "{screen}");
    h.press(KeyCode::Esc, KeyModifiers::NONE).keys("/");
    assert!(h.screen().trim_end().ends_with("\n/"));
    h.press(KeyCode::Esc, KeyModifiers::NONE).keys(" ?");
    assert!(matches!(h.app.overlay, Some(Overlay::Help { .. })));
}

#[test]
fn new_request_is_created_from_template() {
    let mut h = Harness::new();
    h.keys("a");
    assert_eq!(h.app.line.text(), "01-basics/");
    h.keys("create-user")
        .press(KeyCode::Enter, KeyModifiers::NONE);
    let path = h.root.join("01-basics/create-user.yaml");
    assert!(path.exists());
    assert_eq!(
        h.app.editor.as_ref().map(|e| e.path()),
        Some(path.as_path())
    );
    assert_eq!(h.app.workspace.request_name(&path), "Create user");
}

#[test]
fn imports_and_exports_postman_from_the_command_line() {
    let mut h = Harness::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/full.postman_collection.json");
    h.keys(&format!(":import {}", fixture.display()))
        .press(KeyCode::Enter, KeyModifiers::NONE);
    let screen = h.screen();
    assert!(screen.contains("Store API"), "{screen}");
    assert!(
        screen.contains("imported collection 'Store API' with 8 requests as a folder"),
        "{screen}"
    );
    assert_eq!(
        h.app
            .selected
            .as_ref()
            .map(|p| h.app.workspace.request_name(p))
            .as_deref(),
        Some("Login")
    );
    h.keys(":export out/demo.json")
        .press(KeyCode::Enter, KeyModifiers::NONE);
    let exported: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(h.root.join("out/demo.json")).unwrap())
            .unwrap();
    let basics = &exported["item"][0];
    assert_eq!(basics["name"], "01-basics");
    assert!(basics["item"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["name"] == "Store API"));
    assert!(h.root.join("01-basics/store-api/folder.yaml").exists());
    assert!(h.root.join("out/dev.postman_environment.json").exists());
}

fn enter(h: &mut Harness) -> &mut Harness {
    h.press(KeyCode::Enter, KeyModifiers::NONE)
}

fn esc(h: &mut Harness) -> &mut Harness {
    h.press(KeyCode::Esc, KeyModifiers::NONE)
}

#[test]
fn edits_and_saves_the_request_inline() {
    let mut h = Harness::new();
    let path = h.app.selected.clone().unwrap();
    h.keys("i");
    assert_eq!(h.app.focus, Focus::Request);
    assert_eq!(
        h.app.editor.as_ref().map(|e| e.path().to_path_buf()),
        Some(path.clone())
    );
    h.keys("ggA v2");
    let screen = h.screen();
    if std::env::var_os("LAZYPOST_PRINT").is_some() {
        println!("{screen}");
    }
    assert!(screen.contains("INSERT"), "{screen}");
    assert!(
        screen.contains(&format!("Edit {} [+]", h.app.workspace.relative(&path))),
        "{screen}"
    );
    assert!(screen.contains("✓ valid"), "{screen}");
    esc(&mut h).keys(":w");
    enter(&mut h);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.lines().next().unwrap().ends_with(" v2"), "{saved}");
    assert!(h.app.workspace.request_name(&path).ends_with(" v2"));
    assert!(!h.app.has_unsaved_changes());
    assert!(h.screen().contains("NORMAL"));
    h.keys("v");
    assert!(h.screen().contains(" VISUAL "));
    esc(&mut h).keys(":q");
    enter(&mut h);
    assert!(h.app.editor.is_none());
}

#[test]
fn invalid_yaml_is_flagged_and_unsaved_changes_block_quitting() {
    let mut h = Harness::new();
    let path = h.app.selected.clone().unwrap();
    let original = std::fs::read_to_string(&path).unwrap();
    h.keys("iggOheader: {}");
    esc(&mut h);
    assert!(
        h.screen().contains("✗ unknown field `header`"),
        "{}",
        h.screen()
    );
    h.keys(":q");
    enter(&mut h);
    assert!(h.app.editor.is_some());
    h.press(KeyCode::Char('h'), KeyModifiers::CONTROL).keys("q");
    assert!(!h.app.should_quit);
    assert!(h.screen().contains("unsaved changes"));
    h.press(KeyCode::Char('l'), KeyModifiers::CONTROL)
        .keys(":q!");
    enter(&mut h);
    assert!(h.app.editor.is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
}

#[test]
fn ctrl_s_saves_and_moving_away_closes_a_clean_editor() {
    let mut h = Harness::new();
    let path = h.app.selected.clone().unwrap();
    h.keys("iggdd");
    h.press(KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(!std::fs::read_to_string(&path).unwrap().starts_with("name:"));
    h.keys("u");
    h.press(KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(std::fs::read_to_string(&path).unwrap().starts_with("name:"));
    h.press(KeyCode::Char('h'), KeyModifiers::CONTROL).keys("j");
    assert!(h.app.editor.is_none());
    assert_ne!(h.app.selected.as_ref(), Some(&path));
}

fn accept(h: &mut Harness) {
    h.press(KeyCode::Tab, KeyModifiers::NONE);
}

#[test]
fn suggestions_fill_a_new_request() {
    let mut h = Harness::new();
    h.keys("iggdGi");
    h.keys("meth");
    assert!(h.screen().contains("HTTP method"), "{}", h.screen());
    accept(&mut h);
    assert!(h.app.assist.popup().is_some());
    h.keys("po");
    h.screen();
    enter(&mut h);
    enter(&mut h);
    h.keys("ur");
    accept(&mut h);
    h.keys("{{ba");
    accept(&mut h);
    h.keys("/orders");
    esc(&mut h);
    h.keys("ohea");
    accept(&mut h);
    h.keys("cont");
    h.press(KeyCode::Char('n'), KeyModifiers::CONTROL);
    h.press(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let label = h.app.assist.popup().unwrap().current().label.clone();
    accept(&mut h);
    esc(&mut h);
    let lines = h.app.editor.as_ref().unwrap().lines().to_vec();
    assert_eq!(
        lines,
        [
            "method: POST",
            "url: \"{{base_url}}/orders\"",
            "headers:",
            &format!("  {label}: "),
        ]
    );
    h.keys("u");
    assert_eq!(h.app.editor.as_ref().unwrap().lines().len(), 2);
}

#[test]
fn suggestions_can_be_closed_and_turned_off() {
    let mut h = Harness::new();
    h.keys("iggdGi");
    h.keys("me");
    assert!(h.app.assist.popup().is_some());
    h.press(KeyCode::Char('e'), KeyModifiers::CONTROL);
    assert!(h.app.assist.popup().is_none());
    h.keys("t");
    assert!(h.app.assist.popup().is_some());
    esc(&mut h);
    assert!(h.app.assist.popup().is_none());
    h.keys(":set nocomplete");
    enter(&mut h);
    h.keys("ccme");
    assert!(h.app.assist.popup().is_none());
    h.press(KeyCode::Char(' '), KeyModifiers::CONTROL);
    assert!(h.app.assist.popup().is_some());
    let settings = std::fs::read_to_string(h.app.settings_path.as_ref().unwrap()).unwrap();
    assert!(settings.contains("complete: false"), "{settings}");
}

#[test]
fn every_form_of_ctrl_space_opens_the_list() {
    let shift = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
    for (code, modifiers) in [
        (KeyCode::Char(' '), KeyModifiers::CONTROL),
        (KeyCode::Char('2'), shift),
        (KeyCode::Char('@'), shift),
        (KeyCode::Null, KeyModifiers::NONE),
    ] {
        let mut h = Harness::new();
        h.keys("iGo");
        assert!(h.app.assist.popup().is_none());
        h.press(code, modifiers);
        assert!(h.app.assist.popup().is_some(), "{code:?} {modifiers:?}");
        assert!(lines(&h).last().unwrap().trim().is_empty());
    }
}

#[test]
fn symbols_typed_with_alt_gr_are_text() {
    let alt_gr = KeyModifiers::CONTROL | KeyModifiers::ALT;
    let mut h = Harness::new();
    h.press(KeyCode::Char('/'), alt_gr);
    assert!(matches!(h.app.overlay, Some(Overlay::Picker(_))));
    h.press(KeyCode::Esc, KeyModifiers::NONE);
    h.keys(":");
    h.press(KeyCode::Char('@'), alt_gr);
    assert_eq!(h.app.line.text(), "@");
    h.press(KeyCode::Esc, KeyModifiers::NONE);
    h.keys("iccurl: ");
    for symbol in ['{', '{', 'w'] {
        h.press(KeyCode::Char(symbol), alt_gr);
    }
    assert_eq!(lines(&h)[0], "url: {{");
    assert!(h.app.assist.popup().is_some());
    h.press(KeyCode::Esc, KeyModifiers::NONE);
    h.keys("cc");
    let mut pasted = burst("vars:\n  a: [1]");
    for key in &mut pasted {
        if matches!(key.code, KeyCode::Char('[' | ']')) {
            key.modifiers = alt_gr;
        }
    }
    h.app.handle_keys(&pasted, Duration::from_millis(5));
    assert_eq!(lines(&h)[..2], ["vars:", "  a: [1]"]);
}

#[test]
fn a_paste_that_arrives_as_keys_never_runs_as_commands() {
    let at_once = Duration::from_millis(5);
    let mut h = Harness::new();
    let before = h.app.workspace.requests.len();
    h.app
        .handle_keys(&burst("curl https://example.com/pasted"), at_once);
    assert_eq!(h.app.workspace.requests.len(), before + 1);
    assert!(h.selected().contains("pasted"), "{}", h.selected());
    h.app.handle_keys(&burst("dydydydydydy"), at_once);
    h.keys("d");
    h.app.handle_keys(&burst("yes, delete it"), at_once);
    assert_eq!(h.app.workspace.requests.len(), before + 1);
    h.press(KeyCode::Esc, KeyModifiers::NONE);
    h.keys(":");
    h.app
        .handle_keys(&burst("theme nord\ntheme dracula\n"), at_once);
    assert_eq!(h.app.mode, Mode::Command);
    assert_eq!(h.app.line.text(), "theme nordtheme dracula");
}

#[test]
fn a_paste_slowed_down_by_a_busy_computer_is_recognized_by_the_clipboard() {
    let slow = Duration::from_secs(3);
    let text = "vars:\n  a: 1\n  b: 2";
    let mut h = Harness::new();
    h.keys("iggdGi");
    h.app.clipboard.copy(text.replace('\n', "\r\n")).unwrap();
    h.app.handle_keys(&burst(text), slow);
    assert_eq!(lines(&h), ["vars:", "  a: 1", "  b: 2"]);
    h.app.clipboard.copy("something else".into()).unwrap();
    h.press(KeyCode::Enter, KeyModifiers::NONE);
    h.app.handle_keys(&burst("c:\nd: 3"), slow);
    assert_eq!(lines(&h)[3..], ["  c:", "    d: 3"]);
}

#[test]
fn a_paste_comes_from_the_clipboard_when_the_keys_match_it() {
    let slow = Duration::from_secs(3);
    let mut h = Harness::new();
    h.keys("iggdG");
    let text = "vars:\n  mood: 😀 ok →\n  b: 2\n";
    h.app.clipboard.copy(text.into()).unwrap();
    let mut keys = burst("ivars:\n  mood:  ok \n  b: 2\n");
    keys.push(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    keys.extend(burst("gg"));
    h.app.handle_keys(&keys, slow);
    assert_eq!(lines(&h), ["vars:", "  mood: 😀 ok →", "  b: 2", ""]);
    let editor = h.app.editor.as_ref().unwrap();
    assert_eq!(editor.mode(), crate::tui::editor::EditorMode::Normal);
    assert_eq!(editor.cursor().row, 0);
}

#[test]
fn a_paste_with_its_last_newline_is_imported_and_not_sent() {
    let slow = Duration::from_secs(3);
    let mut h = Harness::new();
    let curl = "curl https://example.com/again";
    h.app.clipboard.copy(format!("{curl}\r\n")).unwrap();
    h.app.handle_keys(&burst(&format!("{curl}\n")), slow);
    assert!(h.selected().contains("again"), "{}", h.selected());
    assert!(h.app.running.is_empty());
}

#[test]
fn a_deletion_is_only_confirmed_by_a_key_on_its_own() {
    let slow = Duration::from_secs(3);
    let mut h = Harness::new();
    let before = h.app.workspace.requests.len();
    h.app.clipboard.copy("body".into()).unwrap();
    h.app.handle_keys(&burst("body"), slow);
    assert_eq!(h.app.mode, Mode::Normal);
    h.app.handle_keys(&burst("dy"), slow);
    assert!(matches!(h.app.mode, Mode::Prompt(_)));
    assert_eq!(h.app.workspace.requests.len(), before);
    h.keys("y");
    assert_eq!(h.app.workspace.requests.len(), before - 1);
}

#[test]
fn a_paste_fills_the_search_and_the_finder() {
    let mut h = Harness::new();
    h.keys("  ");
    h.app.handle_paste("user\n");
    let Some(Overlay::Picker(picker)) = &h.app.overlay else {
        panic!("the finder is closed");
    };
    assert_eq!(picker.query.text(), "user");
    h.press(KeyCode::Esc, KeyModifiers::NONE);
    h.press(KeyCode::Char('j'), KeyModifiers::CONTROL);
    h.keys("/");
    h.app.handle_paste("token");
    assert_eq!(h.app.search.query, "token");
}

#[test]
fn an_accepted_suggestion_repeats_with_dot() {
    let mut h = Harness::new();
    h.keys("iggdGi");
    h.keys("meth");
    accept(&mut h);
    esc(&mut h);
    h.keys(".");
    let line = h.app.editor.as_ref().unwrap().lines()[0].clone();
    assert_eq!(line.matches("method:").count(), 2, "{line}");
}

#[test]
fn the_command_line_completes_too() {
    let mut h = Harness::new();
    h.keys(":them");
    assert!(h.screen().contains("theme"));
    accept(&mut h);
    assert_eq!(h.app.line.text(), "theme");
    h.keys(" nor");
    accept(&mut h);
    assert_eq!(h.app.line.text(), "theme nord");
    esc(&mut h);
    assert!(h.app.assist.popup().is_none());
    h.keys(":w");
    enter(&mut h);
    assert_eq!(h.app.mode, crate::tui::mode::Mode::Normal);
}

#[test]
fn a_click_accepts_a_suggestion() {
    let mut h = Harness::new();
    h.keys("iggdGi");
    h.keys("me");
    let screen = h.screen();
    let (row, line) = screen
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains("metadata"))
        .or_else(|| {
            screen
                .lines()
                .enumerate()
                .find(|(_, line)| line.contains("◇ method"))
        })
        .expect("a suggestion on the screen");
    let column = line.chars().position(|c| c == '◇').unwrap();
    h.app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: column as u16 + 3,
        row: row as u16,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(h.app.editor.as_ref().unwrap().lines()[0], "method: ");
}

fn burst(text: &str) -> Vec<KeyEvent> {
    text.chars()
        .map(|c| match c {
            '\n' => KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            '\t' => KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
            c => KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
        })
        .collect()
}

fn lines(h: &Harness) -> Vec<String> {
    h.app.editor.as_ref().unwrap().lines().to_vec()
}

#[test]
fn keys_that_pile_up_on_a_busy_computer_are_not_a_paste() {
    let mut h = Harness::new();
    h.keys("iggdGi");
    h.app
        .handle_keys(&burst("scripts:\npo\t"), Duration::from_millis(900));
    assert_eq!(lines(&h), ["scripts:", "  post: |", "    "]);
}

#[test]
fn enter_accepts_only_what_was_on_the_screen() {
    let mut h = Harness::new();
    h.keys("iggdGi");
    h.keys("meth");
    enter(&mut h);
    assert_eq!(lines(&h), ["meth", ""]);
    h.keys("meth");
    h.screen();
    enter(&mut h);
    assert_eq!(lines(&h), ["meth", "method: "]);
    h.keys("po");
    enter(&mut h);
    assert_eq!(lines(&h), ["meth", "method: po", ""]);
}

#[test]
fn an_item_chosen_with_the_keys_is_accepted_even_before_it_is_drawn() {
    let mut h = Harness::new();
    h.keys("iggdGi");
    h.keys("meth");
    h.press(KeyCode::Char('n'), KeyModifiers::CONTROL);
    h.press(KeyCode::Char('p'), KeyModifiers::CONTROL);
    enter(&mut h);
    assert_eq!(lines(&h), ["method: "]);
}

#[test]
fn pasted_bursts_keep_their_indentation() {
    let mut h = Harness::new();
    h.keys("iGo");
    h.app
        .handle_keys(&burst("vars:\n  a: 1\n  b: 2"), Duration::from_millis(5));
    esc(&mut h);
    let text = h.app.editor.as_ref().unwrap().text();
    assert!(text.ends_with("vars:\n  a: 1\n  b: 2\n"), "{text}");
}

#[test]
fn theme_picker_previews_and_saves_the_choice() {
    let mut h = Harness::new();
    let saved = h.app.settings_path.clone().unwrap();
    let before = crate::tui::theme::palette().name;
    h.keys(" T");
    assert!(matches!(h.app.overlay, Some(Overlay::Picker(_))));
    assert!(h.screen().contains("tokyo-night"));
    h.press(KeyCode::Esc, KeyModifiers::NONE);
    assert_eq!(crate::tui::theme::palette().name, before);
    assert!(!saved.exists());
    h.keys(":theme nord");
    h.press(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(crate::tui::theme::palette().name, "nord");
    assert!(std::fs::read_to_string(&saved)
        .unwrap()
        .contains("theme: nord"));
    h.keys(":theme nope");
    h.press(KeyCode::Enter, KeyModifiers::NONE);
    assert!(h.screen().contains("unknown theme: nope"));
    crate::tui::theme::set_theme(before);
}

#[test]
fn overview_shows_the_request_in_sections() {
    let mut h = Harness::new();
    h.keys("j");
    assert_eq!(h.app.request.tab, RequestTab::Overview);
    let screen = h.screen();
    if std::env::var_os("LAZYPOST_PRINT").is_some() {
        println!("{screen}");
    }
    assert!(screen.contains("▍Query"), "{screen}");
    assert!(screen.contains("page"), "{screen}");
    assert!(screen.contains("lazypost"), "{screen}");
}

#[test]
fn tabs_open_switch_close_and_come_back_after_a_restart() {
    let mut h = Harness::new();
    let first = h.app.selected.clone().unwrap();
    assert_eq!(h.app.open_tabs().len(), 1);
    assert!(!h.app.open_tabs()[0].pinned);
    h.keys("l");
    assert_eq!(h.app.tabs, vec![first.clone()]);
    h.press(KeyCode::Char('h'), KeyModifiers::CONTROL)
        .keys("jl");
    let second = h.app.selected.clone().unwrap();
    h.press(KeyCode::Char('h'), KeyModifiers::CONTROL).keys("j");
    let third = h.app.selected.clone().unwrap();
    let tabs = h.app.open_tabs();
    assert_eq!(tabs.len(), 3);
    assert!(!tabs[2].pinned);
    let header = h.screen().lines().nth(1).unwrap().to_string();
    assert!(
        header.contains(&h.app.workspace.request_name(&second)),
        "{header}"
    );
    assert!(
        header.contains(&h.app.workspace.request_name(&third)),
        "{header}"
    );
    h.keys("H");
    assert_eq!(h.app.selected.as_ref(), Some(&second));
    h.keys("H");
    assert_eq!(h.app.selected.as_ref(), Some(&first));
    h.keys("L]");
    assert_eq!(h.app.selected.as_ref(), Some(&second));
    assert_eq!(h.app.request.tab, RequestTab::Source);
    h.keys("zc");
    h.app.save_session();

    let mut restored = App::new(&h.root);
    restored.settings_path = h.app.settings_path.clone();
    assert_eq!(restored.tabs, vec![first.clone(), second.clone()]);
    assert_eq!(restored.selected.as_ref(), Some(&second));
    assert_eq!(restored.request.tab, RequestTab::Source);

    h.keys(" bd");
    assert_eq!(h.app.tabs, vec![first.clone()]);
    assert_eq!(h.app.selected.as_ref(), Some(&first));
    h.keys(" bp");
    assert!(h.app.tabs.is_empty());
}

#[test]
fn switches_between_recent_workspaces() {
    let mut h = Harness::new();
    let other = h.root.join("other-api");
    scaffold(&other).unwrap();
    std::fs::write(other.join("lazypost.yaml"), "name: Other API\n").unwrap();
    h.app.remember_workspace();
    h.keys(&format!(":workspace {}", other.display()));
    h.press(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(h.app.workspace.root, other);
    assert!(h.screen().contains("Other API"));
    h.keys(" W");
    let screen = h.screen();
    assert!(matches!(h.app.overlay, Some(Overlay::Picker(_))));
    assert!(screen.contains("Other API"), "{screen}");
    assert!(screen.contains("httpbin demo"), "{screen}");
    h.press(KeyCode::Esc, KeyModifiers::NONE);
    let saved = std::fs::read_to_string(h.app.settings_path.as_ref().unwrap()).unwrap();
    assert_eq!(saved.matches("- ").count(), 2, "{saved}");
}

#[test]
fn edits_workspace_files_from_goto_keys() {
    let mut h = Harness::new();
    h.keys("gc");
    assert!(h
        .app
        .editor
        .as_ref()
        .unwrap()
        .path()
        .ends_with("lazypost.yaml"));
    assert!(h.screen().contains("Edit lazypost.yaml"));
    h.keys("ZQ");
    assert!(h.app.editor.is_none());
    h.press(KeyCode::Char('h'), KeyModifiers::CONTROL)
        .keys("ge");
    assert!(
        h.app
            .editor
            .as_ref()
            .unwrap()
            .path()
            .ends_with("envs/dev.yaml")
            || h.app
                .editor
                .as_ref()
                .unwrap()
                .path()
                .ends_with("envs\\dev.yaml")
    );
}

mod mouse;

mod live {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::tui::pane::ResponseTab;
    use crate::vars::Scope;

    fn serve() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream);
                let mut request_line = String::new();
                reader.read_line(&mut request_line).unwrap();
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:")
                    {
                        length = value.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let mut parts = request_line.split_whitespace();
                let payload = serde_json::json!({
                    "method": parts.next(),
                    "path": parts.next(),
                    "body": String::from_utf8_lossy(&body),
                })
                .to_string();
                let response = format!(
                    "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                    payload.len()
                );
                let _ = reader.into_inner().write_all(response.as_bytes());
            }
        });
        port
    }

    fn live_harness() -> Harness {
        let port = serve();
        let h = Harness::new();
        std::fs::write(
            h.root.join("envs/dev.yaml"),
            format!("base_url: http://127.0.0.1:{port}\nuser: maria\n"),
        )
        .unwrap();
        std::fs::write(
            h.root.join("01-basics/form.yaml"),
            r#"name: Create
method: POST
url: "{{base_url}}/users"
body:
  json:
    user: "{{user}}"
scripts:
  post: |
    pm.test("created", () => pm.response.to.have.status(201));
    pm.environment.set("created_path", pm.response.json().path);
    console.log("done");
"#,
        )
        .unwrap();
        let mut h = h;
        h.app = App::new(&h.root);
        h.app.settings_path = Some(h.root.join(".settings").join("config.yaml"));
        h.app.clipboard = crate::tui::clipboard::Clipboard::internal();
        h
    }

    fn show(h: &mut Harness) -> String {
        let screen = h.screen();
        if std::env::var_os("LAZYPOST_PRINT").is_some() {
            println!("{screen}\n");
        }
        screen
    }

    fn painted(h: &Harness, color: ratatui::style::Color) -> String {
        let buffer = h.terminal.backend().buffer();
        let area = buffer.area;
        (19..area.height - 2)
            .flat_map(|y| (34..area.width).map(move |x| (x, y)))
            .filter(|at| buffer[*at].bg == color)
            .map(|at| buffer[at].symbol())
            .collect()
    }

    fn send_and_focus_response(h: &mut Harness) {
        h.press(KeyCode::Enter, KeyModifiers::NONE);
        wait_until(h, |app| app.running.is_empty() && !app.results.is_empty());
        h.press(KeyCode::Char('j'), KeyModifiers::CONTROL);
    }

    fn older(h: &mut Harness) {
        h.press(KeyCode::Char('o'), KeyModifiers::CONTROL);
    }

    fn newer(h: &mut Harness) {
        h.press(KeyCode::Char('i'), KeyModifiers::CONTROL);
    }

    #[test]
    fn ctrl_c_cancels_a_request_and_keeps_the_last_response() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut h = Harness::new();
        std::fs::write(
            h.root.join("slow.yaml"),
            format!("name: Slow\nmethod: GET\nurl: http://127.0.0.1:{port}/\n"),
        )
        .unwrap();
        h.app.reload(false);
        let path = h.root.join("slow.yaml");
        h.app.select(&path);
        h.press(KeyCode::Enter, KeyModifiers::NONE);
        let _open = listener.accept().unwrap();
        h.press(KeyCode::Char('c'), KeyModifiers::CONTROL);
        wait_until(&mut h, |app| app.running.is_empty());
        assert!(h.app.results.is_empty());
        assert!(show(&mut h).contains("Slow: cancelled"));
    }

    #[test]
    fn travels_through_positions_sections_and_panes() {
        let mut h = live_harness();
        send_and_focus_response(&mut h);
        h.screen();
        h.keys("G");
        let bottom = h.app.reader_cursor(Focus::Response);
        assert_ne!(bottom.row, 0);
        h.keys("]");
        h.screen();
        assert_eq!(h.app.response.tab, ResponseTab::Headers);

        older(&mut h);
        assert_eq!(h.app.response.tab, ResponseTab::Body);
        assert_eq!(h.app.reader_cursor(Focus::Response), bottom);
        older(&mut h);
        assert_eq!(h.app.reader_cursor(Focus::Response).row, 0);
        newer(&mut h);
        assert_eq!(h.app.reader_cursor(Focus::Response), bottom);
        h.keys("gg");
        newer(&mut h);
        assert!(h.screen().contains("no newer position"));
        h.keys("G2");
        older(&mut h);
        assert_eq!(h.app.response.tab, ResponseTab::Body);
    }

    #[test]
    fn travels_between_requests_and_skips_explorer_browsing() {
        let mut h = live_harness();
        let first = h.selected();
        h.keys("jj");
        let third = h.selected();
        assert_ne!(first, third);
        h.keys("l");
        assert_eq!(h.app.focus, Focus::Request);
        h.keys("G");
        let place = h.app.reader_cursor(Focus::Request);
        h.keys(" fwho");
        enter(&mut h);
        assert_eq!(h.selected(), "02-auth/02-me.yaml");

        older(&mut h);
        assert_eq!(h.selected(), third);
        assert_eq!(h.app.reader_cursor(Focus::Request), place);
        h.keys("9");
        older(&mut h);
        assert_eq!(h.selected(), first);
        older(&mut h);
        assert!(h.screen().contains("no older position"));
        h.keys("9");
        newer(&mut h);
        assert_eq!(h.selected(), "02-auth/02-me.yaml");
    }

    #[test]
    fn tab_goes_forward_only_when_ctrl_i_is_not_distinct() {
        let mut h = live_harness();
        h.keys("lG");
        older(&mut h);
        h.press(KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(h.app.focus, Focus::Request);
        assert_ne!(h.app.reader_cursor(Focus::Request).row, 0);
        h.press(KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(h.app.focus, Focus::Response);

        let mut h = live_harness();
        newer(&mut h);
        h.keys("lG");
        older(&mut h);
        h.press(KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(h.app.focus, Focus::Response);
    }

    #[test]
    fn traveling_never_loses_unsaved_edits() {
        let mut h = live_harness();
        h.keys("li");
        assert!(h.app.editor.is_some());
        older(&mut h);
        assert!(h.app.editor.is_none());
        newer(&mut h);
        assert!(h.app.editor.is_some());
        h.keys("x");
        older(&mut h);
        assert!(h.app.has_unsaved_changes());
        assert!(h.screen().contains("unsaved changes"));
        h.keys("u");
        older(&mut h);
        assert!(h.app.editor.is_none());
    }

    #[test]
    fn traveling_skips_deleted_requests() {
        let mut h = live_harness();
        let first = h.selected();
        h.keys("ljk fpost");
        enter(&mut h);
        let deleted = h.app.selected.clone().unwrap();
        h.keys(" fwho");
        enter(&mut h);
        std::fs::remove_file(&deleted).unwrap();
        h.app.reload(false);
        older(&mut h);
        assert_eq!(h.selected(), first);
    }

    #[test]
    fn reveals_variables() {
        let mut h = live_harness();
        h.keys("l/user}}");
        enter(&mut h);
        h.keys("K");
        let screen = h.screen();
        assert!(screen.contains("user · env:dev"), "{screen}");
        assert!(screen.contains("maria"));
        h.snapshot("variable");
        h.keys("yyq");
        assert_eq!(h.app.clipboard.last_copied().map(str::trim), Some("maria"));

        h.keys(" k");
        let screen = h.screen();
        assert!(screen.contains("Variables used · env dev"), "{screen}");
        assert!(screen.contains("base_url  http://127.0.0.1:"));
        assert!(screen.contains("user      maria"));
        h.snapshot("used-variables");
        h.keys("q vK");
        assert!(matches!(h.app.overlay, Some(Overlay::Value(_))));
        h.keys("q");
        assert!(matches!(h.app.overlay, Some(Overlay::Variables { .. })));
        h.keys("q");

        h.app.set_environment(None);
        h.keys("K");
        let screen = h.screen();
        assert!(
            screen.contains("{{user}} is not defined (no environment)"),
            "{screen}"
        );
        h.keys(" k");
        assert!(h.screen().contains("(not defined)"));
    }

    #[test]
    fn response_is_a_read_only_vim_buffer() {
        let mut h = live_harness();
        let token = format!("eyJ{}ENDMARK", "x".repeat(150));
        std::fs::write(
            h.root.join("envs/dev.yaml"),
            std::fs::read_to_string(h.root.join("envs/dev.yaml"))
                .unwrap()
                .replace("user: maria", &format!("user: {token}")),
        )
        .unwrap();
        h.app.reload(true);
        send_and_focus_response(&mut h);
        assert!(!h.screen().contains("ENDMARK"));

        h.keys("/path");
        enter(&mut h);
        h.keys("f:wyi\"");
        assert_eq!(h.app.clipboard.last_copied(), Some("/users"));
        assert!(h
            .screen()
            .contains("copied 6 chars inside lazypost: /users"));
        assert_eq!(painted(&h, crate::tui::theme::palette().green), "/users");
        h.keys("wviw");
        h.screen();
        assert_eq!(painted(&h, crate::tui::theme::palette().visual), "users");
        h.snapshot("visual");
        h.keys("y");
        h.snapshot("yank");
        h.keys("ggsus");
        h.snapshot("jump");
        assert!(h.screen().contains("sus"));
        let labels = painted(&h, crate::tui::theme::palette().magenta);
        let label = labels.chars().next().expect("a label is painted");
        let before = h.app.reader_cursor(Focus::Response);
        h.keys(&label.to_string());
        assert_ne!(h.app.reader_cursor(Focus::Response), before);
        h.screen();
        assert!(painted(&h, crate::tui::theme::palette().magenta).is_empty());

        h.keys("ggjza");
        show(&mut h);
        assert!(h.screen().contains("··· "));
        h.keys("zR/body");
        enter(&mut h);
        h.keys("K");
        let screen = show(&mut h);
        assert!(screen.contains("Value"));
        assert!(screen.contains("ENDMARK"));
        h.keys("q");
        assert!(h.app.overlay.is_none());

        h.keys(":set wrap");
        enter(&mut h);
        assert!(show(&mut h).contains("ENDMARK"));

        h.keys("dd");
        assert!(h.screen().contains("read-only here"));
        assert!(h.app.results.values().next().is_some());
    }

    #[test]
    fn i_on_the_yaml_tab_edits_at_the_same_line() {
        let mut h = live_harness();
        h.press(KeyCode::Char('l'), KeyModifiers::CONTROL)
            .keys("]3j");
        h.keys("i");
        let editor = h.app.editor.as_ref().expect("editor opened");
        assert_eq!(editor.cursor().row, 3);
    }

    fn wait_until(h: &mut Harness, done: impl Fn(&App) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(&h.app) {
            assert!(Instant::now() < deadline, "timed out");
            std::thread::sleep(Duration::from_millis(20));
            h.app.process_worker_events();
        }
    }

    fn echo_socket() -> u16 {
        use futures_util::{SinkExt, StreamExt};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                listener.set_nonblocking(true).unwrap();
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                let (stream, _) = listener.accept().await.unwrap();
                let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
                while let Some(Ok(frame)) = socket.next().await {
                    if frame.is_text() {
                        socket.send(frame).await.unwrap();
                    }
                }
            });
        });
        port
    }

    #[test]
    fn chats_over_a_websocket() {
        let port = echo_socket();
        let mut h = Harness::new();
        let path = h.root.join("chat.yaml");
        std::fs::write(
            &path,
            format!(
                "name: Chat\nurl: ws://127.0.0.1:{port}/\nvars:\n  who: maria\nscripts:\n  post: |\n    pm.test('echoes', () => pm.expect(pm.response.messages.filter((m) => m.type === 'received').length).to.equal(1));\n"
            ),
        )
        .unwrap();
        h.app.reload(false);
        h.app.select(&path);
        h.press(KeyCode::Enter, KeyModifiers::NONE);
        wait_until(&mut h, |app| app.is_live(&path));
        h.press(KeyCode::Enter, KeyModifiers::NONE);
        h.keys("hi {{who}}");
        h.press(KeyCode::Enter, KeyModifiers::NONE);
        wait_until(&mut h, |app| {
            app.results[&path]
                .response
                .as_ref()
                .is_some_and(|response| response.text == "hi maria")
        });
        let screen = h.screen();
        assert!(screen.contains("Send a message"), "{screen}");
        h.press(KeyCode::Esc, KeyModifiers::NONE);
        let screen = h.screen();
        assert!(screen.contains("LIVE"), "{screen}");
        h.press(KeyCode::Char('c'), KeyModifiers::CONTROL);
        wait_until(&mut h, |app| app.running.is_empty());
        let output = &h.app.results[&path];
        assert_eq!((output.passed(), output.failed()), (2, 0), "{output:?}");
        let screen = h.screen();
        assert!(screen.contains("hi maria"), "{screen}");
        assert!(!screen.contains("LIVE"), "{screen}");
    }

    #[test]
    fn keeps_and_compares_previous_responses() {
        let mut h = live_harness();
        for user in ["maria", "joana"] {
            h.app.execute_command(&format!("set user {user}"));
            h.app.run_current();
            wait_until(&mut h, |app| app.running.is_empty());
        }
        h.app.execute_command("diff");
        let screen = h.screen();
        assert!(screen.contains("Compare the response with"), "{screen}");
        h.press(KeyCode::Enter, KeyModifiers::NONE);
        let screen = h.screen();
        assert!(
            screen
                .lines()
                .any(|l| l.contains("-") && l.contains("maria")),
            "{screen}"
        );
        assert!(
            screen
                .lines()
                .any(|l| l.contains("+") && l.contains("joana")),
            "{screen}"
        );
        h.press(KeyCode::Char('q'), KeyModifiers::NONE);
        h.keys(" h");
        assert!(h.screen().contains("Previous responses"));
        h.press(KeyCode::Down, KeyModifiers::NONE)
            .press(KeyCode::Enter, KeyModifiers::NONE);
        let shown = h.app.result().and_then(|r| r.response.as_ref()).unwrap();
        assert!(shown.text.contains("maria"));
        h.app.execute_command("history clear");
        h.app.execute_command("history");
        assert!(h.app.overlay.is_none());
    }

    #[test]
    fn edits_cookies_as_text() {
        let mut h = live_harness();
        h.app.execute_command("cookies");
        h.keys("i127.0.0.1:")
            .press(KeyCode::Enter, KeyModifiers::NONE)
            .keys("- session=abc")
            .press(KeyCode::Esc, KeyModifiers::NONE);
        h.app.execute_command("wq");
        assert_eq!(h.app.worker.session().cookies.len(), 1);
        h.app = App::new(&h.root);
        let yaml = h.app.worker.session().cookies.to_yaml();
        assert!(yaml.contains("session=abc"), "{yaml}");
        h.app.execute_command("clearcookies");
        h.app = App::new(&h.root);
        assert_eq!(h.app.worker.session().cookies.len(), 0);
    }

    #[test]
    fn runs_once_per_data_row_and_shows_the_visualization() {
        let mut h = live_harness();
        let root = h.app.workspace.root.clone();
        std::fs::write(root.join("users.csv"), "user,age\nana,31\nlia,28\n").unwrap();
        std::fs::create_dir_all(root.join("only")).unwrap();
        std::fs::write(
            root.join("only/row.yaml"),
            "name: Row\nmethod: POST\nurl: \"{{base_url}}/{{user}}\"\nscripts:\n  post: |\n    pm.test(\"age\", () => pm.expect(Number(pm.iterationData.get(\"age\"))).to.be.above(18));\n    pm.visualizer.set(\"<h1>Hello {{who}}</h1>\", { who: pm.iterationData.get(\"user\") });\n",
        )
        .unwrap();
        h.app.reload(false);
        h.app.select(&root.join("only/row.yaml"));
        h.app.execute_command("runfolder users.csv");
        wait_until(&mut h, |app| {
            app.runner.as_ref().is_some_and(|r| !r.is_running())
        });
        let screen = h.screen();
        assert!(screen.contains("1/2 Row"), "{screen}");
        assert!(screen.contains("2/2 Row"), "{screen}");
        assert!(screen.contains("tests 2/2"), "{screen}");
        h.press(KeyCode::Esc, KeyModifiers::NONE);
        h.app.response.tab = ResponseTab::Visual;
        let screen = h.screen();
        assert!(screen.contains("Hello lia"), "{screen}");
        h.app.execute_command("runall missing.csv");
        assert!(h.screen().contains("missing.csv"));
    }

    #[test]
    fn sends_request_and_shows_response() {
        let mut h = live_harness();
        h.press(KeyCode::Enter, KeyModifiers::NONE);
        wait_until(&mut h, |app| {
            app.running.is_empty() && !app.results.is_empty()
        });
        let screen = h.screen();
        if std::env::var_os("LAZYPOST_PRINT").is_some() {
            println!("{screen}");
        }
        assert!(screen.contains("201 Created"));
        assert!(screen.contains(r#""path": "/users""#));
        assert!(screen.contains("✓ 2/2"));
        assert_eq!(
            h.app
                .state
                .stored(Scope::Environment, h.app.env_name())
                .get("created_path")
                .map(String::as_str),
            Some("/users")
        );
        h.press(KeyCode::Char('j'), KeyModifiers::CONTROL)
            .keys("gtgt");
        assert_eq!(h.app.response.tab, ResponseTab::Tests);
        assert!(h.screen().contains("✓ created"));
        h.keys("gt");
        assert!(h.screen().contains("done"));
    }

    #[test]
    fn responses_are_kept_between_sessions() {
        let mut h = live_harness();
        let path = h.app.selected.clone().unwrap();
        h.press(KeyCode::Enter, KeyModifiers::NONE);
        wait_until(&mut h, |app| {
            app.running.is_empty() && !app.results.is_empty()
        });
        let mut restored = App::new(&h.root);
        restored.settings_path = h.app.settings_path.clone();
        let output = restored.results.get(&path).expect("restored response");
        assert_eq!(output.response.as_ref().map(|r| r.status), Some(201));
        assert_eq!(output.passed(), 2);
        h.app = restored;
        assert!(h.screen().contains("201 Created"));
    }

    #[test]
    fn sending_from_the_editor_saves_first() {
        let mut h = live_harness();
        let path = h.app.selected.clone().unwrap();
        h.keys("iggA edited");
        h.press(KeyCode::Esc, KeyModifiers::NONE).keys(" r");
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .starts_with("name: Create edited"));
        wait_until(&mut h, |app| {
            app.running.is_empty() && !app.results.is_empty()
        });
        assert!(h.screen().contains("201 Created"));
        assert!(h.app.editor.is_some());
    }

    #[test]
    #[ignore]
    fn writes_snapshots() {
        let mut h = live_harness();
        h.keys("l");
        h.press(KeyCode::Char('h'), KeyModifiers::CONTROL)
            .keys("jl");
        h.press(KeyCode::Char('h'), KeyModifiers::CONTROL)
            .keys("jk");
        h.snapshot("01-start");
        h.press(KeyCode::Enter, KeyModifiers::NONE);
        wait_until(&mut h, |app| {
            app.running.is_empty() && !app.results.is_empty()
        });
        h.snapshot("02-response");
        h.press(KeyCode::Char('j'), KeyModifiers::CONTROL)
            .keys("gtgt");
        h.snapshot("03-tests");
        h.press(KeyCode::Char('h'), KeyModifiers::CONTROL).keys(" ");
        h.snapshot("04-leader");
        h.press(KeyCode::Esc, KeyModifiers::NONE).keys("  ");
        h.snapshot("05-picker");
        h.press(KeyCode::Esc, KeyModifiers::NONE).keys("?");
        h.snapshot("06-help");
        h.press(KeyCode::Esc, KeyModifiers::NONE).keys(" v");
        h.snapshot("07-variables");
        h.press(KeyCode::Esc, KeyModifiers::NONE).keys("i5Gwvee");
        h.snapshot("08-editor-visual");
        h.press(KeyCode::Esc, KeyModifiers::NONE)
            .keys("orole: admin");
        h.snapshot("09-editor-insert");
        h.press(KeyCode::Esc, KeyModifiers::NONE).keys("u");
        h.press(KeyCode::Char('h'), KeyModifiers::CONTROL)
            .keys(" R");
        wait_until(&mut h, |app| {
            app.runner.as_ref().is_some_and(|r| !r.is_running())
        });
        h.snapshot("10-runner");
        h.press(KeyCode::Esc, KeyModifiers::NONE).keys(" T");
        h.snapshot("11-theme-picker");
        h.press(KeyCode::Esc, KeyModifiers::NONE);
        h.keys(" m");
        h.snapshot("12-menu");
        h.press(KeyCode::Esc, KeyModifiers::NONE).keys(" M");
        h.snapshot("13-main-menu");
        h.press(KeyCode::Esc, KeyModifiers::NONE).keys(" n");
        h.snapshot("14-dialog");
        h.press(KeyCode::Esc, KeyModifiers::NONE);
        let port = echo_socket();
        let chat = h.root.join("chat.yaml");
        std::fs::write(
            &chat,
            format!("url: ws://127.0.0.1:{port}/chat\nmessages:\n  - {{ type: join, room: 7 }}\n  - hello there\n"),
        )
        .unwrap();
        h.app.reload(false);
        h.app.select(&chat);
        h.keys("r");
        wait_until(&mut h, |app| {
            app.results
                .get(&chat)
                .and_then(|output| output.response.as_ref())
                .is_some_and(|response| response.messages.len() == 5)
        });
        h.snapshot("17-stream");
        h.press(KeyCode::Char('c'), KeyModifiers::CONTROL);
        let post = h.root.join("01-basics/post-json.yaml");
        h.app.select(&post);
        h.keys("iggohe");
        h.snapshot("18-fields");
        esc(&mut h);
        h.keys("uGoscripts:");
        enter(&mut h);
        h.keys("post: |");
        enter(&mut h);
        h.keys("const body = pm.response.json();");
        enter(&mut h);
        h.keys("body.");
        h.snapshot("19-response-fields");
        esc(&mut h);
        h.keys("ccpm.response.to.");
        h.snapshot("20-api");
        esc(&mut h);
        h.keys("cctest");
        h.snapshot("21-snippets");
        esc(&mut h);
        h.keys(":q!");
        enter(&mut h);
        h.keys(":th");
        h.snapshot("22-command");
        esc(&mut h);
        h.press(KeyCode::Char('h'), KeyModifiers::CONTROL);
        h.keys("a");
        h.snapshot("23-new-request");
        esc(&mut h);
        h.app.select(&post);
        h.keys("iggoheaders:");
        enter(&mut h);
        h.keys("Authorization: Bearer {{");
        h.snapshot("24-variables");
        h.terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        h.snapshot("25-small");
        h.terminal = Terminal::new(TestBackend::new(120, 36)).unwrap();
        crate::tui::theme::set_theme("catppuccin-latte");
        crate::tui::icons::set_icons(crate::tui::icons::IconSet::Nerd);
        esc(&mut h);
        h.keys("ggomethod: ");
        h.snapshot("26-light-nerd");
        crate::tui::icons::set_icons(crate::tui::icons::IconSet::Unicode);
        crate::tui::theme::set_theme(crate::tui::theme::DEFAULT_THEME);
        esc(&mut h);
        h.keys(":q!");
        enter(&mut h);
        h.app.select(&h.root.join("01-basics"));
        h.keys("d");
        h.snapshot("15-delete");
        h.press(KeyCode::Esc, KeyModifiers::NONE);
        crate::tui::icons::set_icons(crate::tui::icons::IconSet::Nerd);
        h.snapshot("16-nerd");
        crate::tui::icons::set_icons(crate::tui::icons::IconSet::Unicode);
        h.press(KeyCode::Char('l'), KeyModifiers::CONTROL);
        for name in crate::tui::theme::theme_names() {
            crate::tui::theme::set_theme(name);
            h.snapshot(&format!("theme-{name}"));
        }
        crate::tui::theme::set_theme(crate::tui::theme::DEFAULT_THEME);
        let create = h.root.join("01-basics/form.yaml");
        h.app.select(&create);
        h.app.focus = Focus::Request;
        h.app.response.tab = ResponseTab::Body;
        h.app.request.tab = RequestTab::Overview;
        h.app.results.retain(|path, _| *path == create);
        h.app.request.viewport.reset();
        if let Some(dir) = std::env::var_os("LAZYPOST_SNAPSHOTS") {
            let full = std::mem::replace(
                &mut h.terminal,
                Terminal::new(TestBackend::new(100, 24)).unwrap(),
            );
            let text = h.screen();
            std::fs::write(PathBuf::from(dir).join("readme.txt"), text).unwrap();
            h.terminal = full;
        }
    }

    #[test]
    fn runs_collection_in_runner() {
        let mut h = live_harness();
        h.keys(" R");
        assert!(matches!(h.app.overlay, Some(Overlay::Runner)));
        wait_until(&mut h, |app| {
            app.runner.as_ref().is_some_and(|r| !r.is_running())
        });
        let screen = h.screen();
        if std::env::var_os("LAZYPOST_PRINT").is_some() {
            println!("{screen}");
        }
        assert!(screen.contains("Run · httpbin demo"));
        assert!(screen.contains("Create"));
        assert!(screen.contains("tests"));
    }
}

#[test]
fn opens_a_request_given_on_the_command_line() {
    let mut h = Harness::new();
    let target = h.app.workspace.order[3].clone();
    assert!(h.app.open_file(&target));
    assert_eq!(h.app.selected.as_ref(), Some(&target));
    assert!(h.app.tabs.contains(&target));
    assert!(!h.app.open_file(&h.root.join("lazypost.yaml")));
}

#[test]
fn gf_in_a_pane_opens_the_request_file() {
    let mut h = Harness::new();
    h.press(KeyCode::Char('l'), KeyModifiers::CONTROL)
        .keys("gf");
    assert!(h.app.pending_edit.is_some());
    h.app.pending_edit = None;
    h.keys(" E");
    assert!(h.app.pending_edit.is_some());
}
