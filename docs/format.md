# Request and workspace format

## Requests

Every `.yaml` or `.yml` file under the workspace is a request, except `lazypost.yaml`,
anything inside `envs/`, hidden folders, `target/` and `node_modules/`. Folders become
folders in the explorer, sorted alphabetically with folders first, so numeric prefixes such
as `01-login.yaml` control the order of the tree and of the collection runner.

| Field | Type | Description |
|---|---|---|
| `name` | string | Name in the explorer. Defaults to the file name. |
| `method` | string | HTTP method, `GET` by default. Any token is accepted. |
| `url` | string | **Required.** `http://` is added when the scheme is missing. |
| `description` | string | Shown at the top of the Preview tab. |
| `vars` | map | Variables visible only to this request. |
| `query` | map | Query parameters appended to the URL. |
| `headers` | map | Headers. They override headers from `lazypost.yaml`, case-insensitively. |
| `auth` | object | See [Auth](#auth). |
| `body` | object | See [Body](#body). |
| `scripts` | object | `pre` and `post` JavaScript with the Postman API, see [scripting.md](scripting.md). |
| `options` | object | See [Options](#options). |

Unknown fields are rejected, so a typo such as `header:` shows up as an error in the
explorer (the request is marked `ERR` and the YAML tab explains why).

Values in `query`, `headers`, `vars` and `form` may be strings, numbers or booleans. Every
string supports `{{variables}}`.

### Body

Use exactly one of these keys:

```yaml
body:
  json:
    name: "{{user}}"
    tags: [a, b]
```

```yaml
body:
  raw: "<user>{{user}}</user>"
  content_type: application/xml
```

```yaml
body:
  form:
    username: "{{user}}"
    remember: true
```

```yaml
body:
  multipart:
    description: avatar
    file: "@./avatar.png"
```

```yaml
body:
  file: ./payload.bin
  content_type: application/octet-stream
```

```yaml
body:
  graphql:
    query: |
      query User($id: ID!) { user(id: $id) { name } }
    variables:
      id: "{{user_id}}"
    operation_name: User
```

| Kind | Default `Content-Type` |
|---|---|
| `json`, `graphql` | `application/json` |
| `raw` | `text/plain; charset=utf-8` |
| `form` | `application/x-www-form-urlencoded` |
| `multipart` | set by the client with the boundary |
| `file` | `application/octet-stream` |

`content_type` or an explicit `Content-Type` header always wins. Paths in `multipart`
(after `@`) and `file` are relative to the request file.

Variables inside `json` are substituted value by value, so a variable containing quotes
still produces valid JSON.

### Auth

```yaml
auth:
  bearer: "{{token}}"
```

```yaml
auth:
  basic:
    username: "{{user}}"
    password: "{{password}}"
```

```yaml
auth:
  apikey:
    name: X-Api-Key
    value: "{{api_key}}"
    in: header
```

`in` may be `header` (default) or `query`. A request without `auth` inherits the one from
`lazypost.yaml`; `auth: { none: true }` turns the inherited one off. An explicit
`Authorization` header always wins over `auth`.

### Options

```yaml
options:
  timeout: 10
  follow_redirects: false
  insecure: true
```

| Option | Default | |
|---|---|---|
| `timeout` | `30` | Seconds, including the body download. |
| `follow_redirects` | `true` | Follows up to 10 redirects. |
| `insecure` | `false` | Accept invalid TLS certificates. |

Request options override the ones in `lazypost.yaml` field by field.

## lazypost.yaml

Optional. Everything here applies to every request.

```yaml
name: Shop API
default_env: dev
vars:
  api: "{{base_url}}/v2"
headers:
  Accept: application/json
auth:
  bearer: "{{token}}"
scripts:
  pre: |
    pm.request.headers.upsert({ key: "X-Trace", value: require("uuid").v4() });
  post: |
    pm.test("fast enough", () => pm.expect(pm.response.responseTime).to.be.below(2000));
options:
  timeout: 15
```

Collection scripts run before the request's own scripts.

lazypost looks for `lazypost.yaml` in the current folder and its parents, so you can start
it from anywhere inside a workspace. Without one, the current folder is the workspace.

## Environments

`envs/<name>.yaml` holds plain `key: value` pairs. `envs/<name>.local.yaml` is merged on top
of `envs/<name>.yaml`, which keeps secrets in a file you add to `.gitignore`. Switch with
`<leader>s` or `:env name`; the choice is remembered in `.lazypost/state.yaml`.

## Editor completion

The schemas in [`schema/`](../schema) work with
[yaml-language-server](https://github.com/redhat-developer/yaml-language-server), which
LazyVim, VS Code and most editors use for YAML. Map them in your editor settings, for
example in Neovim with `yamlls`:

```lua
settings = {
  yaml = {
    schemas = {
      ["/path/to/lazypost/schema/workspace.schema.json"] = "lazypost.yaml",
      ["/path/to/lazypost/schema/request.schema.json"] = { "my-api/**/*.yaml" },
    },
  },
}
```
