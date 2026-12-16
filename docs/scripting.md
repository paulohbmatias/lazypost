# Scripting

Scripts are written in [Rhai](https://rhai.rs/book/), a small JavaScript-like language
embedded in lazypost. They live in the request file, or in `lazypost.yaml` to run for every
request.

```yaml
scripts:
  pre: |
    request.headers["X-Signature"] = base64(request.method + request.url);
  post: |
    test("ok", response.status == 200);
    set("token", response.json.token);
```

## pre scripts

Run before variables are substituted. `request` is a map you can change:

| Field | |
|---|---|
| `request.method` | string |
| `request.url` | string, still with `{{placeholders}}` |
| `request.query` | map of query parameters |
| `request.headers` | map of headers |
| `request.body` | body as text, or `()` for multipart, file and empty bodies |

Assigning a map or array to `request.body` sends it as JSON. Assigning a string sends it as
is, keeping the original content type.

## post scripts

Run after the response arrives, also when the status is an error.

| Field | |
|---|---|
| `response.status` | integer |
| `response.reason` | string, such as `Not Found` |
| `response.headers` | map with lowercase names; repeated headers are joined with `, ` |
| `response.body` | body as text |
| `response.json` | parsed body, or `()` when the body is not JSON |
| `response.time` | milliseconds |
| `response.size` | bytes |
| `response.url` | final URL after redirects |
| `request` | what was actually sent: `method`, `url`, `headers`, `body` |

## Functions

| Function | |
|---|---|
| `get(name)` | variable value as a string, or `()` |
| `has(name)` | whether a variable exists |
| `set(name, value)` | store a runtime variable; maps and arrays are stored as JSON |
| `unset(name)` | remove a runtime variable |
| `env(name)` | process environment variable, or `()` |
| `test(name, condition)` | record a passing or failing test |
| `test(name, \|\| { ... })` | run a closure as a test; it fails if it throws or returns `false` |
| `assert(condition)`, `assert(condition, message)` | throw when the condition is false |
| `assert_eq(actual, expected)` | throw when the values differ |
| `log(value)`, `print(value)` | write a line to the Console tab |
| `json(text)` | parse JSON into a map or array |
| `to_json(value)` | serialize a value as JSON |
| `uuid()` | random UUID v4 |
| `now()` | Unix time in milliseconds |
| `now_iso()` | current UTC time, RFC 3339 |
| `rand_int(low, high)` | random integer in `low..high` |
| `base64(text)`, `unbase64(text)` | Base64 |
| `url_encode(text)` | percent-encoding |

## Tests

```rhai
test("status is 200", response.status == 200);

test("has an id", || {
  assert(response.json.id != (), "missing id");
});

test("lists users", || {
  assert_eq(response.json.users.len(), 3);
});
```

Results appear in the Tests tab, in the response summary (`✓ 3/3`), in the explorer (a red
`✗` next to the status) and in the runner. A script that throws outside a `test` stops the
script and is reported as an error.

## Chaining requests

```yaml
name: Login
method: POST
url: "{{base_url}}/login"
body:
  json: { username: "{{user}}", password: "{{$env.API_PASSWORD}}" }
scripts:
  post: |
    set("token", response.json.token);
```

```yaml
name: Profile
url: "{{base_url}}/me"
auth:
  bearer: "{{token}}"
```

Runtime variables survive restarts (they are saved in `.lazypost/state.yaml`). In the
collection runner each request sees the variables set by the previous ones.

## Limits

Scripts are sandboxed: they cannot touch files or the network, and a script is stopped
after fifty million operations.
