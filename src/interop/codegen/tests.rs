use std::path::PathBuf;

use super::{Language, LANGUAGES};
use crate::http::Part;
use crate::http::{PartValue, ResolvedBody, ResolvedRequest};
use crate::workspace::Options;

fn request(body: ResolvedBody) -> ResolvedRequest {
    ResolvedRequest {
        method: "POST".into(),
        url: "https://api.test/users?a=1".into(),
        headers: vec![
            ("Content-Type".into(), "application/json".into()),
            ("X-Name".into(), "o'neil \"x\"".into()),
        ],
        body,
        options: Options::default(),
        handshake: None,
        stream: Default::default(),
    }
}

fn code(id: &str, request: &ResolvedRequest) -> String {
    Language::find(id).unwrap().generate(request).text
}

#[test]
fn every_language_carries_the_whole_request() {
    let request = request(ResolvedBody::Bytes(b"{\"note\":\"line\"}".to_vec()));
    for language in LANGUAGES {
        let text = language.generate(&request).text;
        for part in ["POST", "https://api.test/users?a=1", "X-Name", "note"] {
            let implied = language.id == "curl" && part == "POST";
            assert!(
                implied || text.contains(part),
                "{}: {part}\n{text}",
                language.id
            );
        }
    }
}

#[test]
fn strings_are_escaped_for_each_language() {
    let request = request(ResolvedBody::Bytes(b"a\nb".to_vec()));
    assert!(code("python", &request).contains(r#""o'neil \"x\"""#));
    assert!(code("php", &request).contains(r#"'X-Name: o\'neil "x"'"#));
    assert!(code("powershell", &request).contains(r#"'o''neil "x"'"#));
    assert!(code("rust", &request).contains(r#".body("a\nb")"#));
}

#[test]
fn multipart_drops_the_content_type_header() {
    let request = request(ResolvedBody::Multipart(vec![
        Part {
            name: "photo".into(),
            value: PartValue::File(PathBuf::from("/tmp/me.png")),
            content_type: Some("image/png".into()),
        },
        Part {
            name: "note".into(),
            value: PartValue::Text("hi".into()),
            content_type: None,
        },
    ]));
    for language in LANGUAGES.iter().filter(|language| language.id != "curl") {
        let text = language.generate(&request).text;
        assert!(!text.contains("application/json"), "{}", language.id);
        assert!(text.contains("/tmp/me.png"), "{}", language.id);
    }
}

#[test]
fn says_what_the_code_leaves_out() {
    let mut request = request(ResolvedBody::Empty);
    request.options.insecure = Some(true);
    let code = Language::find("py").unwrap().generate(&request);
    assert_eq!(
        code.warnings,
        ["not in the code: skipping the certificate check"]
    );
    assert!(Language::find("cobol").is_err());
}
