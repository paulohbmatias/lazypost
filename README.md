# lazypost

Postman in the terminal. Requests are plain YAML files you keep in git, scripts are
Postman-compatible JavaScript (`pm.test`, `pm.expect`, `pm.sendRequest`, CryptoJS, lodash),
and the whole interface is driven by the keyboard with
LazyVim-style motions: `hjkl`, counts, `gg`/`G`, `<C-d>`/`<C-u>`, a `<space>` leader with a
which-key popup, a Telescope-like fuzzy finder and a `:` command line.

```
 ◆ lazypost   ▣ httpbin demo ▾   ● dev ▾                         / Find   ► Run all   ↙  ≡  ◐  ?  →
▌POST Create • ×  GET Get with query ×  +
╭ Collection ───────────── +  ▣  − ╮╭ ↑ Request ───────────────────────  Overview  YAML  Resolved  ╮
│  ▾ 01-basics                     ││  POST   {{base_url}}/users                          ► Send   ┃
│  │ POST Create              201  ││ ──────────────────────────────────────────────────────────── ┃
│  │ GET  Get with query           ││ 1   ▍Body  json                                              ┃
│  │ POST Post JSON                ││   1    {                                                     │
│  ▾ 02-auth                       ││   2      "user": "{{user}}"                                  │
│  │ POST Login                    ││   3    }                                                     │
│  │ GET  Who am I                 │╰ 01-basics/form.yaml ─────────────────────────────────────────╯
│  ▾ 03-misc                       │╭ ↓ Response ───────────  Body  Headers  Tests  Console  Sent  ╮
│  │ GET  I'm a teapot             ││  201 Created   ◷ 1 ms  ·  ↓ 63 B  ·  ✓ 2/2 tests ⧉  ↓  ↵  ≡  │
│                                  ││ ──────────────────────────────────────────────────────────── │
│                                  ││ 1   {                                                        │
│                                  ││   1   "method": "POST",                                      │
│                                  ││   2   "path": "/users",                                      │
│                                  ││   3   "body": "{\"user\":\"maria\"}"                         │
│                                  ││   4 }                                                        │
│                                  ││                                                              │
│                                  ││                                                              │
│                                  ││                                                              │
╰ 6 requests ──────────────────────╯╰──────────────────────────────────────────────────── 21:27:13 ╯
 NORMAL   httpbin demo › 01-basics › form.yaml                                 2 vars  space ? help
⏎ send   v y copy   s jump   K full value   za fold   space w wrap   i edit   space ? help
```

## Highlights

- **Files are the source of truth.** One request per YAML file, folders become the tree.
  Edit them right inside lazypost with a built-in Vim editor (`i`) that validates the YAML
  as you type, in your own `$EDITOR` (`e`) or in another window: the workspace reloads by
  itself when files change.
- **Smart autocomplete.** Fields, values, headers, variables, files and the whole Postman API,
  plus the real fields of the last response inside your scripts. See
  [Autocomplete](docs/completion.md).
- **Variables everywhere.** `{{name}}` works in the URL, query, headers, auth and body,
  resolved from the collection, the active environment, runtime values set by scripts and
  request-local `vars`. Dynamic values like `{{$uuid}}` and `{{$env.TOKEN}}` are built in.
  Unknown variables are underlined in red before you send anything.
- **Postman scripts.** JavaScript on an embedded QuickJS engine with the Postman sandbox:
  `pm.*`, chai assertions, `pm.sendRequest`, `setNextRequest`, the legacy `tests[]` style
  and the bundled lodash, crypto-js, moment, uuid, ajv and tv4. Scripts copied from Postman
  run unchanged.
- **Collection runner.** Run a folder or the whole collection inside the TUI, or headless
  with `lazypost run` for CI, with a non-zero exit code when a test fails, a JUnit report and
  one run per row of a CSV or JSON file.
- **Streaming.** Server-sent events, WebSocket and gRPC (with reflection or `.proto` files), with
  the messages arriving live and a prompt to answer them. See [Streaming](docs/streaming.md).
- **Postman and curl in and out.** Import Postman collections, environments, globals, OpenAPI,
  Swagger, Insomnia and curl commands (from a file or the clipboard), export to Postman v2.1,
  and copy a request as curl, Python, JavaScript, Go and other languages. The round
  trip is lossless and checked against the official Postman schema.
- **Feels like a desktop app.** Buttons, tabs with a close mark, dialogs, right-click menus,
  drag to select text or resize panes, and icons, all with the mouse or the keyboard, over
  SSH too. See [Mouse and menus](docs/keys.md#mouse-and-menus) and
  [icons](docs/themes.md#icons).
- **Tabs, workspaces and sessions.** Requests you send or edit stay open as tabs at the top,
  like buffers in LazyVim. Every workspace remembers its tabs, folded folders and the last
  response of each request, and `<space>W` jumps between recent workspaces. See
  [Workspaces, tabs and sessions](docs/workspaces.md).
- **Responses you can read like code.** The request and response panes are read-only Vim
  buffers: a cursor, every motion, `v` and `yi"` to copy a token, folds for JSON objects and
  arrays (`za`, `zM`, `zR`), soft wrap, and `K` to open a long value in a window that shows
  all of it. Previous responses are kept, `:diff` compares two of them.
- **The Vim you expect.** Registers, macros, marks, `:%s`, jumps with `s`, undo and text objects
  in the built-in editor.
- **Neovim integration.** A plugin in this repository opens lazypost in a floating window,
  like lazygit in LazyVim: `gf` opens the request in the Neovim around it, the session keeps
  running while you edit, and `:LazypostRun` runs the current request in a split. See
  [Neovim](docs/neovim.md).
- **Themes.** Eight color themes (Tokyo Night, Catppuccin Mocha and Latte, Kanagawa, Nord,
  Dracula, Everforest, Gruvbox) with a live preview: `<space>T` or `:theme`. The choice is
  saved for next time, see [Themes](docs/themes.md).
- **Batteries included.** Cookies you can edit, redirects, timeouts, proxy, client certificates, every Postman auth type (bearer,
  basic, API key, OAuth 1 and 2, AWS Signature, Digest, NTLM, JWT, Hawk, Akamai EdgeGrid, ASAP),
  JSON, form, multipart, raw, file and GraphQL bodies, response search.

## Install

### Linux

One static binary for x86_64 and arm64 that runs on any distribution, with nothing else
to install:

```sh
curl -fsSL https://github.com/paulohbmatias/lazypost/releases/latest/download/install.sh | sh
```

The script picks the build for your machine, checks its SHA-256 and puts `lazypost` in
`~/.local/bin`, with the guides as Markdown in `~/.local/share/doc/lazypost`.
`LAZYPOST_INSTALL_DIR=/usr/local/bin` changes the binary folder, `LAZYPOST_DOC_DIR` the
guides folder and `LAZYPOST_VERSION=v0.1.1` pins a release. Running it again updates to the
latest one.

The guides are also built into the binary: `lazypost docs` lists them and
`lazypost docs keys` opens one in your pager, offline, however you installed it.

To do it by hand, download `lazypost-x86_64-unknown-linux-musl.tar.gz` (or the
`aarch64` one) from the [releases](https://github.com/paulohbmatias/lazypost/releases)
and copy `lazypost` to a folder on your `PATH`.

### macOS

The same script, for Apple silicon and Intel:

```sh
curl -fsSL https://github.com/paulohbmatias/lazypost/releases/latest/download/install.sh | sh
```

### Windows

In PowerShell, for 64-bit Windows 10 or later:

```powershell
irm https://github.com/paulohbmatias/lazypost/releases/latest/download/install.ps1 | iex
```

It checks the SHA-256, puts `lazypost.exe` in `%LOCALAPPDATA%\Programs\lazypost` and adds that
folder to your `PATH`. `$env:LAZYPOST_INSTALL_DIR` and `$env:LAZYPOST_VERSION` work as above.

### From source

Anywhere else, with a stable Rust toolchain and a C compiler:

```sh
cargo install --git https://github.com/paulohbmatias/lazypost
```

Or from a clone: `cargo install --path .`

## Coming from Postman

```sh
lazypost import "My API.postman_collection.json" --into my-api
lazypost import "Staging.postman_environment.json" --into my-api
lazypost my-api
```

## Quick start

```sh
lazypost init my-api
lazypost my-api
```

`init` creates a small collection against [httpbin.org](https://httpbin.org) that shows
every feature: environments, query and body variables, a login that stores a token in a
post script and a request that uses it.

Inside the app: move with `j`/`k`, send with `<CR>`, edit with `i` (Vim keys, `<C-s>` saves),
read the response with `<C-j>`, switch open requests with `H`/`L` and sections with `[`/`]`,
find any request with `<space><space>`, switch workspace with `<space>W` and press `?` for
every key.

## Workspace layout

```
my-api/
├── lazypost.yaml            shared name, vars, headers, auth, scripts and options
├── globals.yaml             optional global variables
├── envs/
│   ├── dev.yaml             one file per environment: plain key: value pairs
│   ├── prod.yaml
│   └── prod.local.yaml      merged into prod, keep secrets here and out of git
├── users/
│   ├── folder.yaml          optional: folder name, vars, auth and scripts
│   ├── list.yaml            one request per file
│   └── create.yaml
└── .lazypost/state.yaml     selected environment and runtime variables (git-ignored)
```

A request:

```yaml
name: Create user
method: POST
url: "{{base_url}}/users"
headers:
  X-Request-Id: "{{$uuid}}"
auth:
  bearer: "{{token}}"
body:
  json:
    name: "{{user}}"
    roles: [admin]
scripts:
  post: |
    pm.test("created", () => pm.response.to.have.status(201));
    pm.environment.set("user_id", pm.response.json().id);
```

## Documentation

| Topic | |
|---|---|
| [Request and workspace format](docs/format.md) | every YAML field, bodies, auth, options |
| [Variables](docs/variables.md) | layers, precedence, dynamic values, environments |
| [Scripting](docs/scripting.md) | the Postman `pm` API, tests, libraries, differences |
| [Streaming](docs/streaming.md) | server-sent events, WebSocket and gRPC |
| [Keys and commands](docs/keys.md) | full keymap, leader menu, `:` commands |
| [Autocomplete](docs/completion.md) | keys, what is suggested and where |
| [Import and export](docs/import-export.md) | Postman, OpenAPI, Insomnia, curl, code in 12 formats |
| [Workspaces, tabs and sessions](docs/workspaces.md) | open tabs, recent workspaces, what is saved |
| [Themes](docs/themes.md) | color themes, live preview, where the choice is saved |
| [Command line](docs/cli.md) | `run`, `init`, `import`, `export`, CI usage |
| [Architecture](docs/architecture.md) | how the code is organised |

Editor completion for the YAML files is available through the JSON schemas in
[`schema/`](schema), see [format.md](docs/format.md#editor-completion).

## Development

Building needs a C compiler for QuickJS (MSVC Build Tools on Windows, `gcc` or `clang`
elsewhere).

```sh
cargo test
cargo clippy
cargo run -- init demo
cargo run -- demo
```

Pushing a `v*` tag runs `.github/workflows/release.yml`, which builds and checks the binaries,
publishes the Linux and Windows ones with `install.sh` and `install.ps1`, and adds the macOS ones
to the same release as soon as they are ready. Running the workflow by hand builds everything
without publishing.

`src/script/tests.rs` runs Postman-style scripts against the sandbox, and
`src/tui/complete/script/tests.rs` checks that every suggested member exists in it. The interface
tests render the app into an in-memory terminal and drive it with real key events, including
requests sent to a local HTTP server, so they need no network.

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) at your option.
The bundled lodash, crypto-js and moment keep their MIT licenses in
[`src/script/js/vendor`](src/script/js/vendor).
