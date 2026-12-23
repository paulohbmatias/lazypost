# Architecture

lazypost is a single binary. The interface is synchronous; requests run on worker threads
that report back through a channel. Each worker drives the async HTTP client on one shared
runtime, which is what lets `Cancel` drop a request halfway.

```
src/
├── main.rs            argument parsing and dispatch
├── settings.rs        user configuration file: theme, recent workspaces
├── cli/               headless commands: run, init, curl
├── workspace/         loading files: config, requests, environments, state, tree, scaffold
├── vars/              variable layers, {{placeholder}} parsing, dynamic values
├── script/            QuickJS engine and the Postman sandbox
│   ├── engine.rs      runtime, limits, host functions, event loop
│   ├── host.rs        what scripts change: variables, tests, logs, flow
│   ├── modules.rs     embedded JavaScript and bundled libraries
│   └── js/            the sandbox: pm, chai expect/assert, request/response views
├── http/              the request pipeline
│   ├── template.rs    request definition → editable template (what pre scripts see)
│   ├── resolve.rs     template + variables → concrete request
│   ├── client.rs      sending with reqwest
│   ├── session.rs     what requests share: cookies, OAuth 2 tokens, cancellation
│   ├── identity.rs    client certificates and certificate authorities
│   ├── oauth2/        grants, browser sign-in and the token cache
│   ├── stream/        server-sent events, WebSocket and gRPC: recorder, live input, reflection
│   ├── response.rs    response model
│   ├── script_request.rs  pm.sendRequest
│   ├── flow.rs        setNextRequest in runners
│   └── pipeline.rs    Job: pre scripts → resolve → send → post scripts → RunOutput
├── auth/              request signing: OAuth 1 and 2, AWS SigV4, Digest, NTLM, JWT, Hawk, EdgeGrid, ASAP
├── interop/           import and export
│   ├── curl/          tokenizer, curl → request, request → curl
│   ├── postman/       collection v2.0/v2.1 and environment conversion, URL and field mapping
│   ├── writer.rs      writes imported trees, requests and environments as YAML files
│   └── actions.rs     format detection and the import/export entry points used by the CLI and TUI
└── tui/
    ├── app.rs         application state
    ├── mode.rs        modes, overlays, notices, pending keys
    ├── icons.rs       Nerd Font and Unicode icon sets
    ├── hits.rs        what is under each cell of the screen, for the mouse
    ├── menu.rs        context menus and the main menu
    ├── pane.rs        focus, tabs, motions, viewports
    ├── tree.rs        explorer rows and folding
    ├── content.rs     what each pane shows, shared by rendering, search and copy
    ├── actions/       Action enum and everything an action can do
    ├── input/         batches and pastes, key handling per mode, keymaps, line editor
    ├── render/        drawing: layout, explorer, panes, status line, popups
    ├── highlight/     JSON, YAML, JavaScript and search highlighting
    ├── theme/         palettes and the styles built from the current one
    ├── worker.rs      background execution of jobs and batches
    ├── runner.rs      collection run progress
    ├── picker.rs      fuzzy finder
    ├── editor/        the built-in Vim editor: buffer, command parser, motions, text
    │                  objects, operators, insert and visual modes, undo history, view
    ├── external.rs    launching $EDITOR
    └── terminal.rs    event loop and terminal suspension
```

## Data flow of a request

1. `workspace` parses the YAML into a `RequestDef`.
2. The interface builds a `Job` with the definition, the workspace config and the variable
   layers, and hands it to the `Worker`.
3. `Job::execute` builds a `RequestTemplate`, lets pre scripts edit it, resolves variables
   with a `Resolver`, sends it, runs post scripts and returns a `RunOutput` with the
   response, tests, logs and variable changes.
4. The interface stores the output, applies the variable changes to `State` and saves it.

## Keys

Every key is declared once in `tui/input/keymap.rs` as a `Binding` from keys to an
`Action`. The same tables drive key handling, the which-key popup and the help screen, and
`App::perform` in `tui/actions/mod.rs` is the single place where actions are executed.
Explorer and pane bindings are looked up before the global ones, which is how `h` and `l`
fold folders in the explorer but scroll in the panes.

## Batches and pastes

`tui/input/batch.rs` reads everything that is already waiting as one `Batch`, so a slow
frame never leaves keys behind. Terminals that mark a paste deliver it as one event. The
Windows console does not: the text comes as key presses, mixed with records that crossterm
drops (a lone Shift, half an emoji), and a poll that does not wait gives up on the first of
those. A batch therefore ends only when the console queue is empty, and measures when the
keys arrived instead of when they were read, which matters on a busy computer.

`tui/input/paste.rs` splits a batch into runs of text and decides what was pasted:

1. The clipboard is searched for in the keys (`held.rs`). What is found is replaced by the
   clipboard's own text, which brings back the characters the console lost.
2. Otherwise, text that came faster than anyone types is a paste.

While the keys match the beginning of the clipboard, the batch waits for the rest. A
deletion is only confirmed by a key that arrives on its own.

## Mouse

Drawing and clicking share one source of truth. While a frame is drawn, every widget that
reacts to the mouse adds its rectangle and a `Target` to `Hits`; `tui/input/mouse.rs` asks
`Hits` what is under the pointer and turns the target into the same `Action` a key would
run. The last rectangle added wins, so popups cover what is behind them. `render::strip`
draws a row of labels and buttons and registers each one.

## Sessions

`workspace::Session` is what the interface looks like when you leave: open tabs, the active
request, folded folders, the selected sections, wrap and the explorer. `App::tick` writes it
to `.lazypost/session.yaml` once a second when it changed, and quitting writes it too.
Responses go to `.lazypost/responses.json` as `http::SavedOutput`, a serializable snapshot
of `RunOutput` without the sent request, as soon as they arrive. Paths in both files are
relative to the workspace with `/` separators, so a session survives moving the folder.
Switching workspace saves the session and replaces the whole `App` with a new one.

## Theme

`theme::palette()` returns the current `Palette`, an index into a static list that the
theme picker changes while you move through it. Rendering never stores a color, it asks
for one on every frame, which is what makes the live preview free. `render::draw` paints
`base` over the whole screen first, so the result does not depend on the terminal's own
background.

`cargo test writes_snapshots -- --ignored` with `LAZYPOST_SNAPSHOTS=DIR` writes every main
screen, popup and theme as HTML with the real colors, to review a visual change in a
browser.

## Editor

`tui/editor` does not depend on the rest of the interface. `command::parse` turns the keys
typed so far into `Pending`, `Invalid` or a `Command` (count, operator, motion or text
object), which keeps the Vim grammar in one pure function. `Editor::handle` runs commands
against a `Buffer` and reports what the host must do through `Event` (save, close, open the
command line, search, leader). Undo snapshots and the `.` recording both start when a key
arrives in normal mode with nothing pending and end when the editor is back there, so an
insert session or a visual change is one step. The clipboard is reached through the
`Host` trait; `tui/clipboard.rs` picks the system clipboard or OSC 52 from the
environment (`SSH_TTY`, `DISPLAY`, `WAYLAND_DISPLAY`, `LAZYPOST_CLIPBOARD`), and
`FileKind::validate` in the workspace checks the text as you type.

## Tests

`cargo test` covers variable resolution, scripting, auth signing against published test
vectors (AWS, OAuth 1, Hawk, EdgeGrid, Digest RFCs, MS-NLMP for NTLMv2, jwt.io), curl import and export, the
Postman round trip validated with the official v2.1 schema, fuzzy matching, search, line
editing and the interface. Interface tests render into ratatui's `TestBackend`, press
real keys and assert on the screen; the live ones start a small HTTP server on localhost.
Batches are read from a scripted event source with its own clock, so timing is exact.
