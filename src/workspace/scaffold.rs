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
    pm.test("answered in under 5 s", () => {
      pm.expect(pm.response.responseTime).to.be.below(5000);
    });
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
    pm.test("status is 200", () => pm.response.to.have.status(200));
    pm.test("query was echoed", () => {
      pm.expect(pm.response.json().args).to.include({ page: "1" });
    });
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
    const body = pm.response.json();
    pm.test("status is 200", () => pm.response.to.be.ok);
    pm.test("body was echoed", () => {
      pm.expect(body.json.user).to.equal(pm.environment.get("user"));
      pm.expect(body.json.tags).to.have.members(["demo", "lazypost"]);
    });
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
    pm.test("form was echoed", () => {
      pm.response.to.have.jsonBody("form.user", pm.variables.get("user"));
    });
"#,
    ),
    (
        "02-auth/01-login.yaml",
        r#"name: Login
method: POST
url: "{{base_url}}/anything/login"
headers:
  X-Signature: "{{signature}}"
body:
  json:
    username: "{{user}}"
    nonce: "{{nonce}}"
scripts:
  pre: |
    const nonce = require("uuid").v4();
    pm.environment.set("nonce", nonce);
    pm.variables.set("signature", CryptoJS.HmacSHA256(nonce, "demo-secret").toString());
  post: |
    const sent = pm.response.json().json;
    const token = "tok-" + sent.username + "-" + pm.environment.get("nonce");
    pm.environment.set("token", token);
    console.log("token saved:", token);
    pm.test("token stored", () => pm.expect(pm.environment.has("token")).to.be.true);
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
    pm.test("authenticated", () => pm.response.to.have.status(200));
    pm.test("same token", () => {
      pm.expect(pm.response.json().token).to.equal(pm.environment.get("token"));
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
    pm.test("status is 418", () => pm.response.to.have.status(418));
    const uuid = await pm.sendRequest(pm.environment.get("base_url") + "/uuid");
    pm.test("side request works", () => pm.expect(uuid.json()).to.have.property("uuid"));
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
    pm.test("status is 2xx", () => pm.response.to.be.success);
"#
    )
}
