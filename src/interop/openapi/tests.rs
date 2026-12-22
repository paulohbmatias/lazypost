use serde_json::{json, Value};

use super::import;
use crate::interop::foreign::Foreign;
use crate::interop::ImportedItem;
use crate::workspace::RequestDef;

fn read(yaml: &str) -> Foreign {
    let document: Value = serde_yaml::from_str(yaml).unwrap();
    import(&document).unwrap()
}

fn requests(items: &[ImportedItem]) -> Vec<&RequestDef> {
    items
        .iter()
        .flat_map(|item| match item {
            ImportedItem::Folder { items, .. } => requests(items),
            ImportedItem::Request(request) => vec![request.as_ref()],
        })
        .collect()
}

fn json_body(request: &RequestDef) -> Value {
    let body = request.body.as_ref().unwrap().json.as_ref().unwrap();
    serde_json::to_value(body).unwrap()
}

const PETS: &str = r##"
openapi: 3.1.0
info: { title: Pets, description: A store }
servers:
  - url: https://{region}.pets.test/v1/
    description: production
    variables: { region: { default: br } }
  - url: http://localhost:8080
security: [{ key: [] }]
tags: [{ name: pets, description: All about pets }]
paths:
  /pets/{petId}:
    parameters:
      - { name: petId, in: path, required: true, schema: { type: integer, example: 7 } }
    get:
      tags: [pets]
      summary: Read a pet
      security: []
      parameters:
        - { name: verbose, in: query, schema: { type: boolean } }
        - { name: X-Trace, in: header, required: true, schema: { type: string, format: uuid } }
    put:
      tags: [pets]
      operationId: updatePet
      security: [{ login: [pets.write] }]
      requestBody: { $ref: '#/components/requestBodies/Pet' }
  /files/{name}.json:
    post:
      requestBody:
        content:
          multipart/form-data:
            schema:
              properties:
                photo: { type: string, format: binary }
                note: { type: string }
components:
  securitySchemes:
    key: { type: apiKey, in: query, name: api_key }
    login:
      type: oauth2
      flows:
        authorizationCode: { authorizationUrl: https://l.test/a, tokenUrl: https://l.test/t, scopes: {} }
  requestBodies:
    Pet:
      content:
        application/json: { schema: { $ref: '#/components/schemas/Pet' } }
  schemas:
    Base: { type: object, properties: { id: { type: integer, readOnly: true }, name: { type: string, example: Rex } } }
    Pet:
      allOf:
        - { $ref: '#/components/schemas/Base' }
        - type: object
          properties:
            born: { type: string, format: date }
            kind: { enum: [dog, cat] }
            tags: { type: array, items: { type: string } }
            parent: { $ref: '#/components/schemas/Pet' }
"##;

#[test]
fn reads_openapi_3() {
    let foreign = read(PETS);
    assert!(foreign.warnings.is_empty(), "{:?}", foreign.warnings);
    let config = &foreign.tree.config;
    assert_eq!(config.name.as_deref(), Some("Pets"));
    assert_eq!(
        config.vars.pairs()[0],
        ("base_url".into(), "https://br.pets.test/v1".into())
    );
    assert_eq!(config.auth.as_ref().unwrap().kind(), Some("apikey"));
    assert_eq!(foreign.environments.len(), 2);
    assert_eq!(foreign.environments[0].0, "production");
    let requests = requests(&foreign.tree.items);
    let [read, update, upload] = requests.as_slice() else {
        panic!("{} requests", requests.len());
    };
    assert_eq!(read.url, "{{base_url}}/pets/:petId");
    assert_eq!(read.path_vars.pairs(), [("petId".into(), "7".into())]);
    assert!(read.query.pairs().is_empty());
    assert_eq!(read.query.entries()[0].key, "verbose");
    assert_eq!(read.headers.pairs()[0].0, "X-Trace");
    assert!(read.auth.as_ref().unwrap().none);
    assert_eq!(update.name.as_deref(), Some("updatePet"));
    let login = update.auth.as_ref().unwrap().oauth2.as_ref().unwrap();
    assert_eq!(login["grant_type"], "authorization_code");
    assert_eq!(login["scope"], "pets.write");
    assert_eq!(
        json_body(update),
        json!({ "name": "Rex", "born": "2026-01-01", "kind": "dog", "tags": ["string"], "parent": null })
    );
    assert_eq!(upload.url, "{{base_url}}/files/{{name}}.json");
    let body = upload.body.as_ref().unwrap();
    let fields = body.multipart.as_ref().unwrap().entries();
    assert!(fields[0].is_file());
    assert!(!fields[1].is_file());
}

#[test]
fn reads_swagger_2() {
    let foreign = read(
        r##"
swagger: "2.0"
info: { title: Old }
host: old.test
basePath: /api
schemes: [http, https]
paths:
  /login:
    post:
      consumes: [application/x-www-form-urlencoded]
      parameters:
        - { name: user, in: formData, type: string, required: true, default: ana }
  /items:
    post:
      parameters:
        - { name: body, in: body, schema: { $ref: '#/definitions/Item' } }
        - { name: page, in: query, type: integer, required: true }
definitions:
  Item: { type: object, properties: { price: { type: number }, ok: { type: boolean } } }
"##,
    );
    assert_eq!(
        foreign.tree.config.vars.pairs()[0].1,
        "https://old.test/api"
    );
    let requests = requests(&foreign.tree.items);
    let form = requests[0].body.as_ref().unwrap().form.as_ref().unwrap();
    assert_eq!(form.pairs(), [("user".into(), "ana".into())]);
    assert_eq!(json_body(requests[1]), json!({ "price": 0, "ok": true }));
    assert_eq!(requests[1].query.pairs(), [("page".into(), "0".into())]);
}

#[test]
fn reports_what_it_cannot_resolve() {
    let foreign = read(
        "openapi: 3.0.0\nservers: [{ url: /v1 }]\npaths:\n  /a:\n    get:\n      parameters: [{ $ref: 'other.yaml#/x' }]\n",
    );
    assert_eq!(foreign.warnings.len(), 2, "{:?}", foreign.warnings);
    assert_eq!(foreign.tree.config.vars.pairs()[0].1, "http://localhost/v1");
}
