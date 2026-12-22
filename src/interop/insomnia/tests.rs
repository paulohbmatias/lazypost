use serde_json::Value;

use super::{import, matches};
use crate::interop::foreign::Foreign;
use crate::interop::ImportedItem;
use crate::workspace::RequestDef;

fn read(text: &str) -> Foreign {
    let document: Value = serde_yaml::from_str(text).unwrap();
    assert!(matches(&document));
    import(&document).unwrap()
}

fn request(item: &ImportedItem) -> &RequestDef {
    match item {
        ImportedItem::Request(request) => request,
        ImportedItem::Folder { items, .. } => request(&items[0]),
    }
}

#[test]
fn reads_version_4() {
    let foreign = read(
        r#"{"_type":"export","__export_format":4,"resources":[
        {"_id":"wrk","_type":"workspace","name":"Shop"},
        {"_id":"env","_type":"environment","parentId":"wrk","name":"Base","data":{"host":"https://a.test","api":{"version":2}}},
        {"_id":"dev","_type":"environment","parentId":"env","name":"Dev","data":{"host":"http://localhost"}},
        {"_id":"b","_type":"request","parentId":"wrk","metaSortKey":-1,"name":"Second","method":"GET","url":"{{ _.host }}/b"},
        {"_id":"fld","_type":"request_group","parentId":"wrk","metaSortKey":-5,"name":"Users","environment":{"page":1}},
        {"_id":"a","_type":"request","parentId":"fld","name":"Create","method":"POST",
         "url":"{{ host }}/v{{ _.api.version }}/users",
         "headers":[{"name":"Content-Type","value":"application/json"},{"name":"X-Id","value":"{% uuid 'v4' %}","disabled":true}],
         "parameters":[{"name":"dry","value":"1"}],
         "body":{"mimeType":"application/json","text":"{\"at\":\"{% now 'iso-8601', '' %}\"}"},
         "authentication":{"type":"bearer","token":"{{ _.token }}"},
         "afterResponseScript":"insomnia.test('ok', () => {});"},
        {"_id":"ws","_type":"websocket_request","parentId":"wrk","name":"Live","url":"wss://a.test"}
        ]}"#,
    );
    let config = &foreign.tree.config;
    assert_eq!(config.name.as_deref(), Some("Shop"));
    assert_eq!(
        config.vars.pairs(),
        [
            ("host".into(), "https://a.test".into()),
            ("api.version".into(), "2".into())
        ]
    );
    assert_eq!(foreign.environments[0].0, "Dev");
    assert_eq!(foreign.tree.items.len(), 2);
    let create = request(&foreign.tree.items[0]);
    assert_eq!(create.url, "{{host}}/v{{api.version}}/users");
    assert_eq!(create.headers.entries()[1].text(), "{{$guid}}");
    assert!(create.headers.entries()[1].disabled);
    assert_eq!(
        create.auth.as_ref().unwrap().bearer.as_deref(),
        Some("{{token}}")
    );
    assert_eq!(
        create.body.as_ref().unwrap().raw.as_deref(),
        Some(r#"{"at":"{{$isoTimestamp}}"}"#)
    );
    assert!(create.scripts.post.as_ref().unwrap().starts_with("pm.test"));
    assert_eq!(request(&foreign.tree.items[1]).url, "{{host}}/b");
    assert_eq!(foreign.warnings.len(), 1, "{:?}", foreign.warnings);
}

#[test]
fn reads_version_5() {
    let foreign = read(
        r#"
type: collection.insomnia.rest/5.0
name: Notes
collection:
  - name: Folder
    meta: { sortKey: 1 }
    children:
      - url: "{{ _.url }}/graphql"
        name: Query
        method: POST
        body:
          mimeType: application/graphql
          text: '{"query":"{ me { id } }","variables":{"a":1}}'
        scripts: { preRequest: "insomnia.environment.set('a', 1)" }
        authentication: { type: oauth2, grantType: authorization_code, usePkce: true, clientId: me }
environments:
  name: Base
  data: { url: https://n.test }
  subEnvironments:
    - { name: Local, data: { url: http://localhost } }
"#,
    );
    let query = request(&foreign.tree.items[0]);
    let body = query.body.as_ref().unwrap().graphql.as_ref().unwrap();
    assert_eq!(body.query, "{ me { id } }");
    assert_eq!(
        query.scripts.pre.as_deref(),
        Some("pm.environment.set('a', 1)")
    );
    let auth = query.auth.as_ref().unwrap().oauth2.as_ref().unwrap();
    assert_eq!(auth["grant_type"], "authorization_code_with_pkce");
    assert_eq!(foreign.environments[0].0, "Local");
}
