use super::Stage;
use crate::http::HttpResponse;
use crate::tui::complete::{Kind, Suggestion, CARET};

const MOST_FIELDS: usize = 8;

fn snippet(name: &str, doc: &str, text: String) -> Suggestion {
    Suggestion::new(Kind::Snippet, name)
        .insert(text.replace('$', &CARET.to_string()))
        .detail("snippet")
        .doc(format!("{doc}\n\n{}", text.replace('$', "")))
}

fn about_response(response: Option<&HttpResponse>) -> Vec<Suggestion> {
    let status = response.map_or(200, |response| response.status);
    let mut snippets = vec![
        snippet(
            "testStatus",
            "Check the status code.",
            format!("pm.test(\"status is {status}\", () => pm.response.to.have.status({status}));"),
        ),
        snippet(
            "testTime",
            "Check how long the response took.",
            "pm.test(\"is fast\", () => pm.expect(pm.response.responseTime).to.be.below(1000$));"
                .into(),
        ),
        snippet(
            "testHeader",
            "Check a header of the response.",
            "pm.test(\"has the header\", () => pm.response.to.have.header(\"$\"));".into(),
        ),
        snippet(
            "testValue",
            "Check a value of the JSON.",
            "pm.test(\"has the value\", () => pm.response.to.have.jsonBody(\"$\"));".into(),
        ),
        snippet(
            "saveValue",
            "Keep a value of the response in a variable for the next requests.",
            "pm.environment.set(\"$\", pm.response.json().);".into(),
        ),
        snippet(
            "readBody",
            "Read the JSON of the response.",
            "const body = pm.response.json();\n$".into(),
        ),
    ];
    let fields = response
        .and_then(|response| response.json.as_ref())
        .and_then(|json| json.as_object())
        .filter(|fields| !fields.is_empty());
    if let Some(fields) = fields {
        let names: Vec<String> = fields
            .keys()
            .take(MOST_FIELDS)
            .map(|name| format!("{name:?}"))
            .collect();
        snippets.push(snippet(
            "testFields",
            "Check that the fields of the last response are there.",
            format!(
                "pm.test(\"has the expected fields\", () => {{\n  pm.expect(pm.response.json()).to.include.all.keys({});\n}});",
                names.join(", ")
            ),
        ));
    }
    snippets
}

pub fn all(stage: Stage, response: Option<&HttpResponse>) -> Vec<Suggestion> {
    let mut snippets = match stage {
        Stage::Post => about_response(response),
        Stage::Pre => vec![snippet(
            "signRequest",
            "Send an HMAC signature of the body in a header.",
            "const signature = CryptoJS.HmacSHA256(pm.request.body.raw, pm.environment.get(\"$\")).toString();\npm.request.headers.upsert({ key: \"X-Signature\", value: signature });"
                .into(),
        )],
    };
    snippets.extend([
        snippet(
            "sendRequest",
            "Send another request and wait for it.",
            "const reply = await pm.sendRequest(pm.environment.get(\"$\"));".into(),
        ),
        snippet(
            "sendPost",
            "Send another request with a JSON body.",
            "const reply = await pm.sendRequest({\n  url: \"$\",\n  method: \"POST\",\n  header: { \"Content-Type\": \"application/json\" },\n  body: { mode: \"raw\", raw: JSON.stringify({}) },\n});"
                .into(),
        ),
        snippet("log", "Write to the Console section.", "console.log($);".into()),
    ]);
    snippets
}
