# Import and export

lazypost reads and writes Postman and curl so you can move a collection in either
direction without losing anything. It also imports OpenAPI, Swagger and Insomnia, and turns
a request into code.

| From | To | TUI | CLI |
|---|---|---|---|
| curl command | request file | `<space>i` with the command in the clipboard | `lazypost import --curl '...'` |
| Postman collection v2.0 or v2.1 | workspace or folder | `:import FILE`, or `<space>i` with the JSON in the clipboard | `lazypost import FILE` |
| Postman environment | `envs/<name>.yaml` | `:import FILE` | `lazypost import FILE` |
| Postman globals | `globals.yaml` | `:import FILE` | `lazypost import FILE` |
| OpenAPI 3.x or Swagger 2.0, JSON or YAML | workspace or folder | `:import FILE`, or `<space>i` | `lazypost import FILE` |
| Insomnia export (v4 JSON or v5 YAML) | workspace or folder | `:import FILE`, or `<space>i` | `lazypost import FILE` |
| request | code in 12 formats | `yC`, `:code [LANGUAGE]` | `lazypost export code FILE --lang python` |
| request | curl | `yc`, `<space>c`, `:curl` | `lazypost export curl FILE` |
| request | Postman collection with one item | `yP`, `:postman` | |
| workspace | Postman collection v2.1 | `<space>x`, `:export [FILE]` | `lazypost export postman` |
| environment | Postman environment | exported with the collection | `lazypost export postman -e NAME` |
| `globals.yaml` | Postman globals | exported with the collection | `lazypost export postman --globals` |

The format is detected from the content, so the same command imports a curl command, a
collection, an environment or a globals file.

## Importing

```sh
lazypost import "Store API.postman_collection.json" --into store-api
lazypost import staging.postman_environment.json --into store-api
pbpaste | lazypost import -
lazypost import --curl "curl -X POST https://api.test/login -d user=ana"
```

- A collection imported into a folder without `lazypost.yaml` becomes the workspace: its
  name, description, variables, auth and scripts go to `lazypost.yaml`. Imported into an
  existing workspace it becomes a new folder with a `folder.yaml`.
- Folders and requests keep the Postman order through numeric prefixes such as
  `01-auth/02-refresh-token.yaml`.
- In the TUI, curl commands and collections land in the folder under the cursor, and the
  first imported request is selected.
- Environment variables marked as `secret` in Postman are written to
  `envs/<name>.local.yaml` and left empty in `envs/<name>.yaml`; the imported workspace's
  `.gitignore` already excludes `*.local.yaml`.
- Postman v1 collections are refused: open them in Postman and export them again as
  v2.1.

### curl

The parser accepts what browsers and API docs produce with "copy as cURL":

- bash quoting (`'...'`, `"..."`, `$'...'`), line continuations with `\`, cmd `^` and
  PowerShell backticks, and several commands at once separated by new lines, `;` or `&&`;
- `-X`, `-H`, `-d`, `--data-raw`, `--data-binary`, `--data-urlencode`, `--json`, `-F`,
  `--form-string`, `-G`, `-I`, `-u`, `--digest`, `--ntlm`, `--oauth2-bearer`, `-A`, `-e`,
  `-b`, `-T`, `-k`, `-L`, `-m`, `--url`, `--url-query`; output and verbosity flags such as
  `-s`, `-o` or `--compressed` are ignored, anything else is reported as a warning.

Form bodies become `body.form`, JSON bodies become a raw body with `language: json`, and
the query string is split into `query` only when that does not change the URL.

### OpenAPI and Swagger

Every operation becomes a request, in one folder per tag, with an example of the body built
from the schema (its `example`, `default` or `enum` when there is one).

- The first server becomes the `base_url` variable; when there are several, each one is also
  written as an environment.
- Path parameters become `path_vars`. Optional query parameters and headers are written
  disabled, so the first request sends only what is required.
- Security schemes become `auth`, using the variables `token`, `api_key`, `username`,
  `password`, `client_id` and `client_secret`. Fill in the ones you need.
- References to other files are not followed; bundle the document first. Each one is
  reported as a warning.

### Insomnia

Folders, HTTP requests, scripts, auth, folder variables and sub environments are imported.
Nested variables keep their path as the name (`{{ _.api.version }}` becomes
`{{api.version}}`), and the template tags `uuid`, `timestamp` and `now` become dynamic
values. Other template tags, and gRPC and WebSocket requests, are reported as warnings.

## Code

`yC` lists the formats and copies the request with its variables, headers and auth already
filled in. `:code go` skips the list, and the CLI prints it:

```sh
lazypost export code requests/login.yaml --lang python -e dev
```

`curl`, `httpie`, `powershell` (7 or newer), `python` (requests), `javascript` (fetch),
`axios`, `go`, `java` (OkHttp), `csharp`, `php`, `ruby` and `rust` (reqwest) are available.
Digest and NTLM, certificates, proxy, timeout and redirect options are only written to curl;
the other formats warn when the request uses them.

The code contains the real values, tokens included: check it before sharing.

## Exporting

```sh
lazypost export postman                     # <name>.postman_collection.json in the workspace
lazypost export postman -o out/store.json -e dev -e prod --globals
lazypost export postman --all-envs
lazypost export curl users/create.yaml -e prod
```

`:export` in the TUI writes the collection next to `lazypost.yaml` together with the active
environment and the globals, and tells you which files it wrote. `yP` copies the current
request as a one-item collection: paste it in Postman with **Import > Raw text**.

The curl export uses long options (`--request`, `--header`, `--data-raw`) quoted for bash,
leaves `{{variables}}` resolved with the active environment and includes every header lazypost
would send, so the command reproduces the request exactly.

## What round-trips

Every field of the Postman v2.1 format has a place in lazypost:

| Postman | lazypost |
|---|---|
| `info.name`, `info.description` | `lazypost.yaml` `name`, `description` |
| folders | directories with `folder.yaml` (`name`, `description`, `vars`, `auth`, `scripts`) |
| `variable` on the collection, folders and requests | `vars` |
| `auth` with every type, `noauth` and inheritance | `auth`, see [format.md](format.md#auth) |
| `event` `prerequest` and `test` | `scripts.pre` and `scripts.post` |
| `request.url` query with disabled params, duplicates and descriptions | `query` as a list |
| `request.url.variable` (`:id` path variables) | `path_vars` |
| `request.url.hash` | kept in `url` |
| headers with disabled entries, duplicates and descriptions | `headers` as a list |
| `raw` body with `options.raw.language` | `body.raw` and `body.language` |
| `urlencoded`, `formdata` with files and per-part content types | `body.form`, `body.multipart` |
| `file`, `graphql` | `body.file`, `body.graphql` |
| `protocolProfileBehavior.followRedirects` and `strictSSL` | `options.follow_redirects`, `options.insecure` |
| ids, saved responses, script `packages`, other settings | the `postman:` field of the same file |

The `postman:` field is how nothing gets lost: whatever lazypost does not use itself is
stored there and written back on export. You can delete it when you no longer care about
going back to Postman.

The test suite imports a collection that uses every feature above, writes it to disk,
exports it again and compares the result with the original, then validates the export
against the official Postman v2.1 JSON schema.

Two things have no Postman equivalent and produce a warning on export: `options.timeout`
and headers from `lazypost.yaml`, which are copied into each request because Postman has no
collection-level headers.
