use serde_json::json;

use super::api;
use crate::script::{Event, ScriptRunner, Services};
use crate::vars::Vars;

const SAMPLES: &[(&str, &str)] = &[
    ("Pm", "pm"),
    ("Environment", "pm.environment"),
    ("Variables", "pm.variables"),
    ("Collection", "pm.collectionVariables"),
    ("Globals", "pm.globals"),
    ("Vault", "pm.vault"),
    ("Response", "pm.response"),
    ("Message", "pm.response.messages[0]"),
    ("ResponseCode", "responseCode"),
    ("Request", "pm.request"),
    ("Url", "pm.request.url"),
    ("Body", "pm.request.body"),
    ("List", "pm.request.url.query"),
    ("ResponseHeaders", "pm.response.headers"),
    ("RequestHeaders", "pm.request.headers"),
    ("Cookies", "pm.cookies"),
    ("Info", "pm.info"),
    ("Row", "pm.iterationData"),
    ("Execution", "pm.execution"),
    ("Visualizer", "pm.visualizer"),
    ("Postman", "postman"),
    ("Expectation", "pm.expect(1)"),
    ("ResponseExpectation", "pm.response.to"),
    ("Assert", "assert"),
    ("Console", "console"),
    ("JSON", "JSON"),
    ("Math", "Math"),
    ("ObjectStatic", "Object"),
    ("ArrayStatic", "Array"),
    ("DateStatic", "Date"),
    ("Date", "new Date()"),
    ("PromiseStatic", "Promise"),
    ("Promise", "Promise.resolve(1)"),
    ("String", "Object('text')"),
    ("Number", "Object(1)"),
    ("Array", "[]"),
    ("Lodash", "_"),
    ("CryptoJS", "CryptoJS"),
    ("WordArray", "CryptoJS.SHA256('a')"),
    ("Cipher", "CryptoJS.AES"),
    ("Encodings", "CryptoJS.enc"),
    ("Encoding", "CryptoJS.enc.Hex"),
    ("MomentStatic", "require('moment')"),
    ("Moment", "require('moment')()"),
    ("Uuid", "require('uuid')"),
];

fn missing_in_the_sandbox(code: &str) -> Vec<String> {
    let runner = ScriptRunner::new(Vars::default(), Services::default()).unwrap();
    let bindings = json!({
        "request": { "method": "GET", "url": "https://api.test/", "query": [], "headers": [], "body": null },
        "response": {
            "status": 200, "reason": "OK", "url": "https://api.test/", "header_list": [],
            "body": "{}", "time": 1, "size": 2,
            "messages": [{ "type": "sent", "event": "", "data": "hi", "time": 1 }]
        }
    });
    let result = runner.run(Event::Test, code, bindings);
    assert!(result.is_ok(), "{result:?}");
    runner.finish().logs
}

#[test]
fn every_suggested_member_exists_in_the_sandbox() {
    let mut code = String::new();
    for (section, sample) in SAMPLES {
        let members = api::members(section);
        assert!(!members.is_empty(), "{section} is not in the reference");
        let names: Vec<&str> = members.iter().map(|member| member.name).collect();
        code.push_str(&format!(
            "{{ const it = {sample}; for (const name of {names:?}) if (!(name in it)) console.log(\"{section}.\" + name); }}\n"
        ));
    }
    for member in api::members(api::GLOBAL) {
        code.push_str(&format!(
            "if (typeof {0} === \"undefined\") console.log(\"{0}\");\n",
            member.name
        ));
    }
    let missing = missing_in_the_sandbox(&code);
    assert!(missing.is_empty(), "{missing:?}");
}
