use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::{suggest_command, suggest_document, CommandScene, Kind, Learned, Popup, Scene};
use crate::http::HttpResponse;
use crate::tui::editor::Pos;
use crate::vars::{VarMap, Vars};
use crate::workspace::{scaffold, FileKind, Workspace};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Desk {
    root: PathBuf,
    workspace: Workspace,
    response: HttpResponse,
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn vars() -> Vars {
    let map = |pairs: &[(&str, &str)]| -> VarMap {
        pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    };
    Vars::new(vec![
        ("collection".into(), map(&[("team", "blue")])),
        (
            "env:dev".into(),
            map(&[("base_url", "https://api.test"), ("user", "maria")]),
        ),
        ("vault".into(), map(&[("vault:api_key", "secret")])),
    ])
}

impl Desk {
    fn new() -> Desk {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let name = format!("lazypost-complete-{}-{id}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&root);
        scaffold(&root).unwrap();
        fs::create_dir_all(root.join("files/certs")).unwrap();
        fs::write(root.join("files/photo.png"), "png").unwrap();
        fs::write(root.join("envs/dev.yaml"), "base_url: x\nregion: us\n").unwrap();
        let body = br#"{"user":{"name":"Ana","last-seen":"today"},"items":[{"id":7,"price":3}],"total":1}"#;
        let headers = vec![
            ("Content-Type".to_string(), "application/json".to_string()),
            ("Set-Cookie".to_string(), "session=abc; Path=/".to_string()),
        ];
        Desk {
            workspace: Workspace::load(&root),
            root,
            response: HttpResponse::new(
                201,
                "Created".into(),
                "https://api.test".into(),
                headers,
                body.to_vec(),
                Duration::from_millis(5),
            ),
        }
    }

    fn popup_in(&self, file: &str, text: &str, manual: bool) -> Option<Popup> {
        let path = self.root.join(file);
        let mut cursor = Pos::new(0, 0);
        let lines: Vec<String> = text
            .split('\n')
            .enumerate()
            .map(|(row, line)| {
                if let Some(at) = line.find('^') {
                    cursor = Pos::new(row, line[..at].chars().count());
                }
                line.replacen('^', "", 1)
            })
            .collect();
        let scene = Scene {
            workspace: &self.workspace,
            path: &path,
            kind: FileKind::of(&self.root, &path),
            vars: vars(),
            learned: Rc::new(Learned::default().updated(&self.workspace)),
            response: Some(&self.response),
        };
        let found = suggest_document(&scene, &lines, cursor, manual)?;
        Popup::new(found, manual)
    }

    fn popup(&self, text: &str) -> Option<Popup> {
        self.popup_in("new.yaml", text, false)
    }

    fn labels(&self, text: &str) -> Vec<String> {
        self.popup(text)
            .map(|popup| {
                popup
                    .labels()
                    .iter()
                    .map(|label| label.to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn first(&self, text: &str) -> String {
        self.labels(text).into_iter().next().unwrap_or_default()
    }

    fn inserted(&self, text: &str) -> String {
        let popup = self.popup(text).expect("suggestions");
        popup.choice().item.insert.replace(super::CARET, "^")
    }

    fn script(&self, code: &str) -> Vec<String> {
        self.labels(&format!("scripts:\n  post: |\n    {code}"))
    }

    fn command(&self, line: &str) -> Vec<String> {
        let scene = CommandScene {
            workspace: &self.workspace,
            variables: vec!["base_url".into()],
            stored: vec!["token".into()],
            vault: vec!["api_key".into()],
            recent: Vec::new(),
        };
        suggest_command(&scene, line)
            .and_then(|found| Popup::new(found, true))
            .map(|popup| {
                popup
                    .labels()
                    .iter()
                    .map(|label| label.to_string())
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[test]
fn completes_fields_that_are_not_there_yet() {
    let desk = Desk::new();
    assert_eq!(desk.first("me^"), "method");
    assert_eq!(desk.inserted("me^"), "method: ");
    assert_eq!(desk.inserted("hea^"), "headers:\n  ");
    assert_eq!(desk.inserted("scripts:\n  po^"), "post: |\n  ");
    assert_eq!(desk.inserted("grpc:\n  pro^"), "protos:\n  - ");
    assert_eq!(desk.inserted("me^: GET"), "method");
    assert!(!desk.labels("url: x\nur^").contains(&"url".to_string()));
    assert_eq!(desk.first("auth:\n  oa^"), "oauth2");
    assert_eq!(desk.first("auth:\n  oauth2:\n    gr^"), "grant_type");
    assert!(desk.popup("^").is_none());
    assert!(desk.popup_in("new.yaml", "^", true).unwrap().len() > 10);
}

#[test]
fn completes_the_values_of_each_field() {
    let desk = Desk::new();
    assert_eq!(desk.first("method: ^"), "GET");
    assert_eq!(desk.first("method: pat^"), "PATCH");
    assert!(desk.popup("method: GET^").is_none());
    assert_eq!(desk.labels("options:\n  insecure: ^"), ["true", "false"]);
    assert_eq!(
        desk.first("headers:\n  Content-Type: js^"),
        "application/json"
    );
    assert_eq!(desk.first("headers:\n  conn^"), "Connection");
    assert_eq!(desk.inserted("headers:\n  auth^"), "Authorization: ");
    assert_eq!(
        desk.first("headers:\n  - key: Accept\n    value: html^"),
        "text/html"
    );
    assert_eq!(desk.first("url: x/:order\npath_vars:\n  or^"), "order");
    assert_eq!(desk.first("body:\n  json:\n    sent^"), "sent_at");
    assert_eq!(desk.first("query:\n  tr^"), "trace");
    let popup = desk.popup_in("envs/prod.yaml", "reg^", false).unwrap();
    assert_eq!(popup.labels(), ["region"]);
    let popup = desk.popup_in("lazypost.yaml", "default_env: ^", false);
    assert_eq!(popup.unwrap().labels(), ["dev", "prod"]);
}

#[test]
fn completes_variables_with_the_right_quotes() {
    let desk = Desk::new();
    assert_eq!(desk.inserted("url: {{ba^"), "\"{{base_url}}^\"");
    assert_eq!(desk.inserted("url: \"{{ba^\""), "{{base_url}}");
    assert_eq!(desk.inserted("url: \"{{ba^"), "{{base_url}}^\"");
    assert_eq!(desk.inserted("url: https://x/{{us^"), "{{user}}");
    let choice = desk.popup("url: \"{{ba^se}}/x\"").unwrap().choice();
    assert_eq!((choice.start, choice.end), (6, 14));
    assert_eq!(desk.first("name: {{$randomEm^"), "$randomEmail");
    assert_eq!(desk.first("name: {{vault^"), "vault:api_key");
    assert_eq!(desk.inserted("auth:\n  bearer: us^"), "\"{{user}}^\"");
    assert!(desk
        .labels("name: {{$env.PA^")
        .contains(&"$env.PATH".to_string()));
}

#[test]
fn free_text_never_takes_the_enter_key() {
    let desk = Desk::new();
    let popup = desk.popup("url: ^").unwrap();
    assert!(popup.labels().contains(&"{{base_url}}/get"));
    assert!(!popup.accepts_enter());
    assert!(desk.popup("method: ^").unwrap().accepts_enter());
    assert!(desk.popup("name: Get^").is_none());
    assert!(desk.popup("query:\n  page: ^").is_none());
}

#[test]
fn completes_files() {
    let desk = Desk::new();
    assert_eq!(
        desk.labels("body:\n  file: files/^"),
        ["certs/", "photo.png"]
    );
    assert_eq!(
        desk.first("body:\n  multipart:\n    a: \"@files/ph^"),
        "photo.png"
    );
    assert_eq!(
        desk.labels("grpc:\n  import_paths:\n    - files/^"),
        ["certs/"]
    );
}

#[test]
fn scripts_know_the_postman_api() {
    let desk = Desk::new();
    assert_eq!(desk.script("pm.env^")[0], "environment");
    assert_eq!(desk.script("pm.response.to.have.st^")[0], "status");
    assert_eq!(desk.script("pm.expect(1).to.be.ab^")[0], "above");
    assert_eq!(desk.script("pm.environment.get(\"^")[0], "base_url");
    assert_eq!(desk.script("pm.collectionVariables.get(\"^"), ["team"]);
    assert_eq!(desk.script("pm.vault.get(\"^"), ["api_key"]);
    assert!(desk
        .script("pm.execution.setNextRequest(\"^")
        .contains(&"Login".to_string()));
    assert_eq!(desk.script("require(\"mo^"), ["moment"]);
    assert_eq!(desk.script("pm.sendRequest({ me^"), ["method"]);
    assert_eq!(desk.script("pm.sendRequest({ method: \"po^"), ["POST"]);
    assert!(desk.script("const res^").is_empty());
    assert!(desk.script("// pm.^").is_empty());
    let pre = desk.labels("scripts:\n  pre: |\n    pm.^");
    assert!(pre.contains(&"request".to_string()) && !pre.contains(&"response".to_string()));
    let code = |code: &str| desk.inserted(&format!("scripts:\n  post: |\n    {code}"));
    assert_eq!(code("pm.environment.ge^"), "get(\"^\")");
    assert_eq!(code("pm.environment.ge^(\"a\")"), "get");
    assert_eq!(code("pm.environment.get(\"us^"), "user\"");
    assert_eq!(code("pm.environment.get(\"us^\")"), "user");
}

#[test]
fn scripts_know_the_last_response() {
    let desk = Desk::new();
    assert_eq!(
        desk.script("pm.response.json().^")[..3],
        ["user", "items", "total"]
    );
    assert_eq!(
        desk.script("const body = pm.response.json();\n    body.user.^"),
        ["name", "last-seen"]
    );
    let choice = desk
        .popup("scripts:\n  post: |\n    pm.response.json().user.la^")
        .unwrap()
        .choice();
    assert_eq!(choice.item.insert, "[\"last-seen\"]");
    assert_eq!(choice.start, "    pm.response.json().user".len());
    let items = desk.script("pm.response.json().items.map((it) => it.^");
    assert_eq!(items, ["id", "price"]);
    assert!(desk
        .script("pm.response.to.have.jsonBody(\"^")
        .contains(&"items[0].price".to_string()));
    assert_eq!(
        desk.script("pm.expect(pm.response.json().user).to.have.property(\"^"),
        ["name", "last-seen"]
    );
    assert_eq!(desk.script("pm.cookies.get(\"^"), ["session"]);
    assert_eq!(
        desk.script("pm.response.headers.get(\"ty^"),
        ["Content-Type"]
    );
    let status = desk.inserted("scripts:\n  post: |\n    testSt^");
    assert!(status.contains("status(201)"), "{status}");
    let fields = desk.inserted("scripts:\n  post: |\n    testFi^");
    assert!(
        fields.contains(r#"keys("user", "items", "total")"#),
        "{fields}"
    );
}

#[test]
fn explains_what_it_suggests() {
    let desk = Desk::new();
    let popup = desk
        .popup("scripts:\n  post: |\n    pm.response.json().us^")
        .unwrap();
    let item = popup.current();
    assert_eq!(item.kind, Kind::Property);
    assert!(item.doc.contains("Ana"), "{}", item.doc);
    let popup = desk.popup("url: \"{{ba^").unwrap();
    assert!(popup.current().doc.contains("env:dev"));
}

#[test]
fn completes_commands_and_their_arguments() {
    let desk = Desk::new();
    assert_eq!(desk.command("work")[0], "workspace");
    assert!(desk.command("run").contains(&"runfolder".to_string()));
    assert_eq!(desk.command("env "), ["dev", "prod", "none"]);
    assert_eq!(desk.command("theme nor"), ["nord"]);
    assert_eq!(desk.command("unset "), ["token"]);
    assert_eq!(desk.command("vault unset "), ["api_key"]);
    assert_eq!(desk.command("e envs/pr"), ["prod.yaml"]);
    assert!(desk.command("new 01").contains(&"01-basics/".to_string()));
    assert!(desk.command("set nomo").contains(&"nomouse".to_string()));
    assert!(desk.command("set a b").is_empty());
}
