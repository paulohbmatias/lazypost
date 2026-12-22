# Request and workspace format

## Requests

Every `.yaml` or `.yml` file under the workspace is a request, except `lazypost.yaml`,
`globals.yaml`, `folder.yaml`, anything inside `envs/`, hidden folders, `target/` and
`node_modules/`. Folders become folders in the explorer, sorted by name, so numeric
prefixes such as `01-login.yaml` control the order of the tree and of the collection
runner.

| Field | Type | Description |
|---|---|---|
| `name` | string | Name in the explorer. Defaults to the file name. |
| `method` | string | HTTP method, `GET` by default. Any token is accepted. |
| `url` | string | **Required.** `http://` is added when the scheme is missing. `ws://`, `wss://`, `grpc://` and `grpcs://` are in [streaming.md](streaming.md). |
| `description` | string | Shown at the top of the Overview and Resolved sections. |
| `vars` | key-values | Variables visible only to this request. |
| `path_vars` | key-values | Values for `:name` segments of the URL path, as in Postman. |
| `query` | key-values | Query parameters appended to the URL. |
| `headers` | key-values | Headers. They override headers from `lazypost.yaml`, case-insensitively. |
| `auth` | object | See [Auth](#auth). |
| `body` | object | See [Body](#body). |
| `messages` | list | Messages for a WebSocket or gRPC stream, see [streaming.md](streaming.md). |
| `grpc` | object | `protos` and `import_paths` for gRPC without reflection, see [streaming.md](streaming.md#grpc). |
| `scripts` | object | `pre` and `post` JavaScript with the Postman API, see [scripting.md](scripting.md). |
| `options` | object | See [Options](#options). |
| `postman` | any | Postman fields kept for a lossless export, see [import-export.md](import-export.md). |

Unknown fields are rejected, so a typo such as `header:` shows up as an error in the
explorer (the request is marked `ERR` and the YAML tab explains why).

Values in `query`, `headers`, `vars` and `form` may be strings, numbers or booleans. Every
string supports `{{variables}}`.

### Key-values

`vars`, `path_vars`, `query`, `headers`, `form` and `multipart` take either a map or a list.
The map is the short form; the list keeps order and duplicates and lets an item be
disabled or described, like the tables in Postman:

```yaml
query:
  page: 1
  q: "{{search}}"
```

```yaml
query:
  - key: tag
    value: a
  - key: tag
    value: b
  - key: debug
    value: "true"
    disabled: true
    description: only in staging
```

Path variables replace `:name` segments:

```yaml
url: "{{base_url}}/users/:id"
path_vars:
  id: 42
```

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
  raw: |
    { "name": "{{user}}", "age": {{age}} }
  language: json
```

`language` (`json`, `xml`, `html`, `javascript` or `text`) sets the default `Content-Type`
of a raw body the way Postman does, and keeps raw JSON that is not valid JSON until
variables are replaced.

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
  multipart:
    - key: file
      type: file
      value: ./avatar.png
      content_type: image/png
    - key: meta
      value: '{"public": true}'
      content_type: application/json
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
(after `@`, or with `type: file`) and `file` are relative to the request file.
`disabled: true` keeps the body in the file without sending it.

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

`in` may be `header` (default) or `query`.

Every other Postman auth type uses the same parameter names as Postman, so a collection
exported from Postman maps one to one:

```yaml
auth:
  oauth2:
    accessToken: "{{access_token}}"
    addTokenTo: header
    headerPrefix: Bearer
```

```yaml
auth:
  awsv4:
    accessKey: "{{aws_key}}"
    secretKey: "{{aws_secret}}"
    region: sa-east-1
    service: execute-api
```

| Type | Parameters |
|---|---|
| `oauth2` | `accessToken`, `addTokenTo` (`header` or `queryParams`), `headerPrefix`; or let lazypost [fetch the token](#oauth-2) |
| `digest` | `username`, `password`; the challenge is answered automatically, or give `realm`, `nonce`, `algorithm`, `qop`, `opaque` |
| `awsv4` | `accessKey`, `secretKey`, `region`, `service`, `sessionToken`, `addAuthDataToQuery` |
| `jwt` | `algorithm`, `secret` or `privateKey`, `payload`, `header`, `addTokenTo`, `headerPrefix`, `queryParamKey` |
| `oauth1` | `consumerKey`, `consumerSecret`, `token`, `tokenSecret`, `signatureMethod`, `addParamsToHeader`, `realm` |
| `hawk` | `authId`, `authKey`, `algorithm`, `user`, `nonce`, `extraData`, `app`, `delegation` |
| `edgegrid` | `accessToken`, `clientToken`, `clientSecret`, `baseURL`, `headersToSign`, `maxBodySize` |
| `asap` | `alg`, `kid`, `iss`, `aud`, `sub`, `privateKey`, `claims`, `exp` |
| `ntlm` | `username` (`DOMAIN\\user` works too), `password`, `domain`, `workstation`; NTLMv2 with the negotiate, challenge and authenticate messages on one HTTP/1.1 connection |

Every parameter supports `{{variables}}`. Auth is inherited: a request without `auth` uses
the one from the closest `folder.yaml`, then `lazypost.yaml`; `auth: { none: true }` turns
the inherited one off. An explicit `Authorization` header always wins over `auth`.

#### OAuth 2

Leave `accessToken` out and describe where the token comes from. lazypost fetches it before
sending, keeps it in `.lazypost/tokens.yaml` (never in git), reuses it until it expires and
renews it with the refresh token when there is one:

```yaml
auth:
  oauth2:
    grant_type: client_credentials
    accessTokenUrl: https://login.example.com/oauth/token
    clientId: "{{client_id}}"
    clientSecret: "{{client_secret}}"
    scope: read write
```

| `grant_type` | Needs |
|---|---|
| `client_credentials` (default without `authUrl`) | `accessTokenUrl`, `clientId`, `clientSecret` |
| `password_credentials` | the same plus `username` and `password` |
| `authorization_code` (default with `authUrl`) | `authUrl`, `accessTokenUrl`, `clientId` |
| `authorization_code_with_pkce` | the same; `challengeAlgorithm` is `S-256` or `plain` |
| `implicit` | `authUrl`, `clientId` |

The last three open your browser to sign in. Register the `redirect_uri` with the provider;
it must point to this computer and defaults to `http://localhost:8765/callback`. They work in
the app; `lazypost run` uses the token saved by the app and renews it when it can.

Optional: `scope`, `audience`, `resource`, `state`, `refreshTokenUrl`,
`client_authentication` (`header`, the default, or `body`), and the Postman lists
`authRequestParams`, `tokenRequestParams` and `refreshRequestParams`. `:signout` forgets
every token.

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
| `ca` | | PEM file with certificate authorities to trust besides the system ones. |
| `certificate` | | Client certificate for mutual TLS, see below. |
| `proxy` | system | `http://`, `https://` or `socks5://` address, with `user:password@` if needed. `none` ignores the system proxy and the `HTTP_PROXY` variables. |
| `max_messages` | | Stop a [stream](streaming.md) after receiving this many messages. |

```yaml
options:
  ca: certs/company-ca.pem
  certificate:
    cert: certs/client.pem
    key: certs/client.key
    passphrase: "{{cert_passphrase}}"
    hosts: [api.bank.com, "*.bank.com"]
```

`certificate` takes PEM files (`cert` and `key`, which may be one file and may be encrypted)
or a PKCS#12 file (`pfx: certs/client.p12`). `hosts` limits where it is sent; without it, the
certificate goes to every host. Paths are relative to the file they are written in. Keep the
keys out of git and the passphrase in a `.local.yaml` environment.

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

Collection scripts run before folder scripts, which run before the request's own scripts.

## folder.yaml

Optional, in any folder. It names the folder and holds what its requests inherit:

```yaml
name: Authentication
description: Login and tokens
vars:
  realm: users
auth:
  basic:
    username: "{{user}}"
    password: "{{password}}"
scripts:
  pre: console.log("auth folder");
```

## globals.yaml

Optional, at the root of the workspace. Its variables are the lowest layer, below the
collection variables, matching Postman globals.

lazypost looks for `lazypost.yaml` in the current folder and its parents, so you can start
it from anywhere inside a workspace. Without one, the current folder is the workspace.

## Environments

`envs/<name>.yaml` holds `key: value` pairs, or a key-values list. `envs/<name>.local.yaml`
is merged on top of `envs/<name>.yaml`, which keeps secrets in a file you add to
`.gitignore`; on export to Postman its variables are marked as `secret`. Switch with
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
      ["/path/to/lazypost/schema/folder.schema.json"] = "**/folder.yaml",
      ["/path/to/lazypost/schema/request.schema.json"] = { "my-api/**/*.yaml" },
    },
  },
}
```
