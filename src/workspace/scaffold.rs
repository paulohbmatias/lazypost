use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

const FILES: &[(&str, &str)] = &[
    (
        "lazypost.yaml",
        r#"name: httpbin demo
default_env: dev
headers:
  Accept: application/json
scripts:
  post: |
    test("answered in under 5 s", response.time < 5000);
"#,
    ),
    (
        "envs/dev.yaml",
        r#"base_url: https://httpbin.org
user: maria
"#,
    ),
    (
        "envs/prod.yaml",
        r#"base_url: https://httpbin.org
user: joao
"#,
    ),
    (
        ".gitignore",
        r#".lazypost/
envs/*.local.yaml
"#,
    ),
    (
        "01-basics/get.yaml",
        r#"name: Get with query
method: GET
url: "{{base_url}}/get"
query:
  page: 1
  trace: "{{$uuid}}"
scripts:
  post: |
    test("status is 200", response.status == 200);
    test("query was echoed", response.json.args.page == "1");
"#,
    ),
    (
        "01-basics/post-json.yaml",
        r#"name: Post JSON
method: POST
url: "{{base_url}}/post"
body:
  json:
    user: "{{user}}"
    sent_at: "{{$isoTimestamp}}"
    tags: [demo, lazypost]
scripts:
  post: |
    test("status is 200", response.status == 200);
    test("body was echoed", response.json.json.user == get("user"));
"#,
    ),
    (
        "01-basics/form.yaml",
        r#"name: Post form
method: POST
url: "{{base_url}}/post"
body:
  form:
    user: "{{user}}"
    remember: true
scripts:
  post: |
    test("form was echoed", response.json.form.user == get("user"));
"#,
    ),
    (
        "02-auth/01-login.yaml",
        r#"name: Login
method: POST
url: "{{base_url}}/anything/login"
body:
  json:
    username: "{{user}}"
    nonce: "{{nonce}}"
scripts:
  pre: |
    set("nonce", uuid());
  post: |
    let token = "tok-" + response.json.json.username + "-" + get("nonce");
    set("token", token);
    log("token saved: " + token);
    test("token stored", has("token"));
"#,
    ),
    (
        "02-auth/02-me.yaml",
        r#"name: Who am I
method: GET
url: "{{base_url}}/bearer"
auth:
  bearer: "{{token}}"
scripts:
  post: |
    test("authenticated", response.status == 200);
    test("same token", || {
      assert(response.json.token == get("token"), "token mismatch");
    });
"#,
    ),
    (
        "03-misc/teapot.yaml",
        r#"name: I'm a teapot
method: GET
url: "{{base_url}}/status/418"
scripts:
  post: |
    test("status is 418", response.status == 418);
"#,
    ),
];

pub fn scaffold(dir: &Path) -> Result<Vec<PathBuf>> {
    let existing: Vec<&str> = FILES
        .iter()
        .map(|(rel, _)| *rel)
        .filter(|rel| dir.join(rel).exists())
        .collect();
    if !existing.is_empty() {
        bail!("refusing to overwrite: {}", existing.join(", "));
    }
    let mut written = Vec::new();
    for (rel, content) in FILES {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, content)?;
        written.push(path);
    }
    Ok(written)
}

pub fn request_template(name: &str) -> String {
    format!(
        r#"name: {name}
method: GET
url: "{{{{base_url}}}}/"
headers:
  Accept: application/json
scripts:
  post: |
    test("status is 2xx", response.status >= 200 && response.status < 300);
"#
    )
}
