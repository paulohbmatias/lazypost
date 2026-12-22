use serde_json::{json, Value};

use super::{Event, NextRequest, ScriptRunner, Services, TestResult, VarChange};
use crate::http::Iteration;
use crate::vars::{Scope, Vars};

fn response() -> Value {
    json!({
        "status": 200,
        "reason": "OK",
        "url": "https://api.test/users/7",
        "header_list": [
            ["Content-Type", "application/json; charset=utf-8"],
            ["Set-Cookie", "session=abc; Path=/"],
            ["X-Rate", "10"]
        ],
        "body": "{\"id\":7,\"name\":\"Ana\",\"tags\":[\"a\",\"b\"],\"profile\":{\"age\":31,\"email\":\"ana@test\"}}",
        "time": 42,
        "size": 86
    })
}

fn request() -> Value {
    json!({
        "name": "Get user",
        "method": "GET",
        "url": "https://api.test/users/7",
        "query": [],
        "headers": [{ "key": "Accept", "value": "application/json" }],
        "body": null
    })
}

fn new_runner() -> ScriptRunner {
    ScriptRunner::new(
        Vars::default(),
        Services {
            request_name: "Get user".into(),
            ..Services::default()
        },
    )
    .unwrap()
}

fn run_test_script(code: &str) -> (Result<Value, String>, Vec<TestResult>, Vec<String>) {
    let runner = new_runner();
    let result = runner.run(
        Event::Test,
        code,
        json!({ "request": request(), "response": response() }),
    );
    let host = runner.finish();
    (result, host.tests, host.logs)
}

fn assert_all_pass(code: &str) {
    let (result, tests, logs) = run_test_script(code);
    assert!(result.is_ok(), "script failed: {result:?}");
    assert!(!tests.is_empty(), "no tests ran");
    for test in &tests {
        assert!(
            test.passed,
            "test '{}' failed: {:?}\nlogs: {logs:?}",
            test.name, test.message
        );
    }
}

fn failures(code: &str) -> Vec<String> {
    let (_, tests, _) = run_test_script(code);
    tests
        .into_iter()
        .filter(|t| !t.passed)
        .map(|t| t.message.unwrap_or_default())
        .collect()
}

#[test]
fn postman_response_assertions() {
    assert_all_pass(
        r#"
        pm.test("status", () => {
            pm.response.to.have.status(200);
            pm.response.to.have.status("OK");
            pm.response.to.be.ok;
            pm.response.to.be.success;
            pm.response.to.be.json;
            pm.response.to.not.be.error;
            pm.expect(pm.response.code).to.equal(200);
            pm.expect(pm.response.code).to.be.oneOf([200, 201]);
        });
        pm.test("headers", () => {
            pm.response.to.have.header("content-type");
            pm.response.to.have.header("X-Rate", "10");
            pm.expect(pm.response.headers.get("Content-Type")).to.include("application/json");
            pm.expect(pm.response.headers.has("x-rate")).to.be.true;
        });
        pm.test("body", () => {
            const body = pm.response.json();
            pm.expect(body).to.be.an("object");
            pm.expect(body.name).to.eql("Ana");
            pm.expect(body).to.have.property("id", 7);
            pm.expect(body).to.have.nested.property("profile.age").that.is.above(30);
            pm.expect(body.tags).to.have.lengthOf(2).and.include("b");
            pm.expect(body.tags).to.have.members(["b", "a"]);
            pm.expect(body).to.include.keys("id", "name");
            pm.expect(body).to.deep.include({ profile: { age: 31, email: "ana@test" } });
            pm.expect(pm.response.text()).to.match(/Ana/);
            pm.response.to.have.jsonBody("profile.email", "ana@test");
        });
        pm.test("timing and cookies", () => {
            pm.expect(pm.response.responseTime).to.be.below(1000);
            pm.expect(pm.cookies.get("session")).to.equal("abc");
            pm.expect(pm.response.responseSize).to.be.a("number");
        });
        pm.test("schema", () => {
            const schema = { type: "object", required: ["id", "name"], properties: { id: { type: "integer" } } };
            pm.response.to.have.jsonSchema(schema);
            pm.expect(tv4.validate(pm.response.json(), schema)).to.be.true;
            const Ajv = require("ajv");
            pm.expect(new Ajv().validate(schema, pm.response.json())).to.be.true;
        });
        "#,
    );
}

#[test]
fn failing_assertions_explain_themselves() {
    let messages = failures(
        r#"
        pm.test("wrong status", () => pm.response.to.have.status(404));
        pm.test("wrong value", () => pm.expect(pm.response.json().name).to.equal("Bia"));
        pm.test("wrong length", () => pm.expect([1, 2]).to.have.lengthOf(3));
        pm.test("thrown error", () => { throw new Error("boom"); });
        pm.test("missing property", () => pm.expect({}).to.have.property("id"));
        "#,
    );
    assert_eq!(messages.len(), 5);
    assert!(
        messages[0].contains("status code 404 but got 200"),
        "{}",
        messages[0]
    );
    assert!(
        messages[1].contains("expected 'Ana' to equal 'Bia'"),
        "{}",
        messages[1]
    );
    assert!(
        messages[2].contains("length of 3 but got 2"),
        "{}",
        messages[2]
    );
    assert_eq!(messages[3], "boom");
    assert!(messages[4].contains("property 'id'"), "{}", messages[4]);
}

#[test]
fn variables_scopes_and_changes() {
    let runner = new_runner();
    runner
        .run(
            Event::Test,
            r#"
            const body = pm.response.json();
            pm.environment.set("userId", body.id);
            pm.collectionVariables.set("name", body.name);
            pm.globals.set("flag", true);
            pm.variables.set("local", "only here");
            postman.setEnvironmentVariable("legacy", "yes");
            pm.environment.unset("gone");
            pm.test("read back", () => {
                pm.expect(pm.environment.get("userId")).to.equal("7");
                pm.expect(pm.variables.get("local")).to.equal("only here");
                pm.expect(pm.variables.replaceIn("user {{userId}}")).to.equal("user 7");
                pm.expect(pm.environment.has("name")).to.be.false;
                pm.expect(pm.collectionVariables.get("name")).to.equal("Ana");
                pm.expect(pm.variables.get("flag")).to.equal("true");
                pm.expect(pm.globals.toObject()).to.eql({ flag: "true" });
            });
            "#,
            json!({ "response": response() }),
        )
        .unwrap();
    let host = runner.finish();
    assert!(host.tests.iter().all(|t| t.passed), "{:?}", host.tests);
    let changes: Vec<_> = host
        .changes
        .iter()
        .map(|change| (change.scope, change.name.as_str(), change.value.as_deref()))
        .collect();
    assert_eq!(
        changes,
        vec![
            (Scope::Environment, "userId", Some("7")),
            (Scope::Collection, "name", Some("Ana")),
            (Scope::Globals, "flag", Some("true")),
            (Scope::Environment, "legacy", Some("yes")),
        ]
    );
}

#[test]
fn legacy_sandbox_globals() {
    assert_all_pass(
        r#"
        const data = JSON.parse(responseBody);
        tests["status is 200"] = responseCode.code === 200;
        tests["has name"] = data.name === "Ana";
        tests["header"] = postman.getResponseHeader("X-Rate") === "10";
        tests["time"] = responseTime < 1000;
        tests["cookie"] = postman.getResponseCookie("session").value === "abc";
        "#,
    );
}

#[test]
fn bundled_libraries() {
    assert_all_pass(
        r#"
        pm.test("lodash", () => {
            pm.expect(_.map([1, 2], (n) => n * 2)).to.eql([2, 4]);
            pm.expect(require("lodash").get({ a: { b: 1 } }, "a.b")).to.equal(1);
        });
        pm.test("crypto-js", () => {
            pm.expect(CryptoJS.MD5("abc").toString()).to.equal("900150983cd24fb0d6963f7d28e17f72");
            const hmac = CryptoJS.HmacSHA256("message", "secret").toString(CryptoJS.enc.Base64);
            pm.expect(hmac).to.equal("i19IcCmVwVmMVz2x4hhmqbgl1KeU0WnXBgoDYFeWNgs=");
            pm.expect(CryptoJS.enc.Base64.stringify(CryptoJS.enc.Utf8.parse("hi"))).to.equal("aGk=");
        });
        pm.test("moment", () => {
            const moment = require("moment");
            pm.expect(moment.utc("2026-01-02").add(1, "day").format("YYYY-MM-DD")).to.equal("2026-01-03");
        });
        pm.test("uuid, btoa, atob", () => {
            pm.expect(require("uuid").v4()).to.match(/^[0-9a-f-]{36}$/);
            pm.expect(btoa("user:pass")).to.equal("dXNlcjpwYXNz");
            pm.expect(atob("dXNlcjpwYXNz")).to.equal("user:pass");
        });
        pm.test("chai", () => {
            const { expect, assert } = require("chai");
            expect(3).to.be.within(1, 5);
            assert.strictEqual(1, 1);
            assert.deepEqual({ a: [1] }, { a: [1] });
            assert.isArray([]);
        });
        "#,
    );
}

#[test]
fn console_output_is_captured() {
    let (_, _, logs) = run_test_script(
        r#"
        console.log("plain", 1, { a: 1 });
        console.warn("careful");
        console.error(new Error("bad"));
        pm.test("x", () => {});
        "#,
    );
    assert_eq!(logs[0], "plain 1 {\n  \"a\": 1\n}");
    assert_eq!(logs[1], "warn: careful");
    assert_eq!(logs[2], "error: bad");
}

#[test]
fn async_tests_promises_and_timers() {
    assert_all_pass(
        r#"
        pm.test("done callback", (done) => {
            setTimeout(() => {
                pm.expect(1).to.equal(1);
                done();
            }, 5);
        });
        pm.test("async function", async () => {
            const value = await new Promise((resolve) => setTimeout(() => resolve(5), 1));
            pm.expect(value).to.equal(5);
        });
        const later = await Promise.resolve("top level await");
        pm.test("awaited at top level", () => pm.expect(later).to.equal("top level await"));
        "#,
    );
    let messages = failures(
        r#"pm.test("rejects", async () => { await Promise.reject(new Error("nope")); });"#,
    );
    assert_eq!(messages, vec!["nope".to_string()]);
}

#[test]
fn errors_outside_tests_fail_the_script() {
    let (result, _, _) = run_test_script("const ok = 1;\npm.response.json().missing.field;");
    let error = result.unwrap_err();
    assert!(error.starts_with("TypeError: "), "{error}");
    assert!(error.contains("(line 2, column "), "{error}");
    let (result, _, _) = run_test_script("setTimeout(() => { throw new Error('later'); }, 1);");
    assert!(result.unwrap_err().starts_with("later (line 1"));
    let (result, _, _) = run_test_script("await Promise.reject(new Error('rejected'));");
    assert!(result.unwrap_err().starts_with("rejected"));
    let (result, _, _) = run_test_script("this is not javascript");
    let error = result.unwrap_err();
    assert!(error.starts_with("SyntaxError: "), "{error}");
}

#[test]
fn infinite_loops_are_interrupted() {
    let runner = new_runner();
    runner.set_timeout(std::time::Duration::from_millis(200));
    let error = runner
        .run(Event::Test, "while (true) {}", json!({}))
        .unwrap_err();
    assert!(error.contains("timed out"), "{error}");
}

#[test]
fn execution_control() {
    let runner = new_runner();
    runner
        .run(
            Event::PreRequest,
            r#"pm.execution.setNextRequest("Login"); pm.execution.skipRequest();"#,
            json!({ "request": request() }),
        )
        .unwrap();
    assert!(runner.skip_requested());
    let host = runner.finish();
    assert_eq!(host.next_request, Some(NextRequest::Named("Login".into())));

    let runner = new_runner();
    runner
        .run(
            Event::Test,
            "postman.setNextRequest(null);",
            json!({ "response": response() }),
        )
        .unwrap();
    assert_eq!(runner.finish().next_request, Some(NextRequest::Stop));
}

#[test]
fn pre_request_mutations_come_back() {
    let runner = new_runner();
    let request = runner
        .run(
            Event::PreRequest,
            r#"
            pm.request.headers.upsert({ key: "accept", value: "text/plain" });
            pm.request.addHeader("X-Signature", CryptoJS.SHA256("payload").toString());
            pm.request.url.query.add({ key: "q", value: "a b" });
            pm.request.body.raw = JSON.stringify({ hello: "world" });
            pm.test("info", () => {
                pm.expect(pm.info.eventName).to.equal("prerequest");
                pm.expect(pm.info.requestName).to.equal("Get user");
                pm.expect(pm.request.url.getHost()).to.equal("api.test");
                pm.expect(pm.request.url.getPath()).to.equal("/users/7");
                pm.expect(pm.request.url.toString()).to.equal("https://api.test/users/7?q=a%20b");
            });
            "#,
            json!({ "request": request() }),
        )
        .unwrap();
    assert!(runner.finish().tests.iter().all(|t| t.passed));
    assert_eq!(
        request["headers"][0],
        json!({ "key": "accept", "value": "text/plain" })
    );
    assert_eq!(request["headers"][1]["key"], "X-Signature");
    assert_eq!(request["headers"][1]["value"].as_str().unwrap().len(), 64);
    assert_eq!(request["query"], json!([{ "key": "q", "value": "a b" }]));
    assert_eq!(request["body"], "{\"hello\":\"world\"}");
}

#[test]
fn send_request_uses_the_host() {
    let services = Services {
        request_name: "x".into(),
        environment: None,
        send: Some(Box::new(|payload: &Value| {
            assert_eq!(payload["method"], "POST");
            assert_eq!(payload["body"], "a=1&b=two%20words");
            json!({ "response": {
                "status": 201, "reason": "Created", "url": payload["url"],
                "header_list": [["Content-Type", "application/json"]],
                "body": "{\"token\":\"t-1\"}", "time": 3, "size": 15
            }})
        })),
        ..Services::default()
    };
    let runner = ScriptRunner::new(Vars::default(), services).unwrap();
    runner
        .run(
            Event::PreRequest,
            r#"
            pm.sendRequest({
                url: "https://auth.test/token",
                method: "POST",
                body: { mode: "urlencoded", urlencoded: [{ key: "a", value: "1" }, { key: "b", value: "two words" }] }
            }, (err, res) => {
                pm.environment.set("token", res.json().token);
                pm.test("callback", () => pm.expect(res).to.have.status(201));
            });
            const res = await pm.sendRequest({ url: "https://auth.test/token", method: "POST", body: "a=1&b=two%20words" });
            pm.test("promise", () => pm.expect(res.code).to.equal(201));
            "#,
            json!({ "request": request() }),
        )
        .unwrap();
    let host = runner.finish();
    assert!(host.tests.iter().all(|t| t.passed), "{:?}", host.tests);
    assert_eq!(
        host.changes,
        vec![VarChange {
            scope: Scope::Environment,
            name: "token".to_string(),
            value: Some("t-1".to_string()),
        }]
    );
}

#[test]
fn iteration_data_vault_and_visualizer() {
    let row = json!({ "id": 7, "name": "Ana" });
    let runner = ScriptRunner::new(
        Vars::default(),
        Services {
            iteration: Iteration {
                index: 1,
                count: 3,
                data: row.as_object().unwrap().clone(),
            },
            ..Services::default()
        },
    )
    .unwrap();
    runner
        .run(
            Event::Test,
            r#"
            pm.test("row", () => {
                pm.expect(pm.info.iteration).to.equal(1);
                pm.expect(pm.info.iterationCount).to.equal(3);
                pm.expect(pm.iterationData.get("id")).to.equal(7);
                pm.expect(data.name).to.equal("Ana");
            });
            await pm.vault.set("key", "s3cret");
            const key = await pm.vault.get("key");
            pm.test("vault", () => {
                pm.expect(key).to.equal("s3cret");
                pm.expect(pm.variables.toObject()).to.eql({});
                pm.expect(pm.variables.replaceIn("{{vault:key}}")).to.equal("s3cret");
            });
            pm.visualizer.set("<b>{{name}}</b>", { name: "Ana" });
            "#,
            json!({ "response": response() }),
        )
        .unwrap();
    let host = runner.finish();
    assert_eq!(host.tests.len(), 2);
    assert!(host.tests.iter().all(|t| t.passed), "{:?}", host.tests);
    assert_eq!(host.changes[0].scope, Scope::Vault);
    let visualization = host.visualization.unwrap();
    assert_eq!(visualization.template, "<b>{{name}}</b>");
    assert_eq!(visualization.data, json!({ "name": "Ana" }));
}
