# Workspaces, tabs and sessions

## Tabs

The bar at the top shows the workspace and the open requests. Moving through the explorer
shows the request under the cursor as a preview tab, in italics, that the next request
replaces. A request becomes a real tab when you send it, edit it (`i`, `e`) or open it with
`l`, the same way VS Code keeps a file once you work on it.

| Keys | |
|---|---|
| `H` `L` | previous / next tab |
| `<space>bd`, `:bd` | close the tab |
| `<space>bo`, `:bo` | close every other tab |
| `<space>bp` | keep the request open as a tab, or unpin it |

A tab shows the method, the name and a dot with the result of the last run: green when the
request and its tests passed, red otherwise. A yellow dot means the editor has unsaved
changes, which also stops the tab from closing.

## Workspaces

A workspace is a folder with a `lazypost.yaml`. Every workspace you open is added to a list
of recent ones in the user configuration file (see [themes](themes.md#choosing-a-theme) for
where it lives).

| | |
|---|---|
| `<space>W` | pick a recent workspace |
| `:workspace PATH`, `:ws PATH` | open any folder as a workspace |

Running `lazypost` without a folder opens the workspace you are in, looking up from the
current directory. When the current directory is not inside a workspace, it opens the most
recent one instead.

## What is saved

Each workspace keeps its own state in `.lazypost/`, which is ignored by git:

| File | |
|---|---|
| `state.yaml` | active environment and the variables stored by scripts and `:set` |
| `vault.yaml` | [vault](variables.md#vault) secrets |
| `cookies.yaml` | cookies, see below |
| `session.yaml` | open tabs, active request, folded folders, selected sections, wrap, explorer, pane sizes |
| `responses.json` | the last response of every request: status, headers, body, tests, console |
| `history/` | the last 20 responses of each request |

The session is written once a second while it changes and when you quit, so closing the
terminal loses at most a second. Responses are written as soon as they arrive. Bodies over
2 MB are cut to their first 2 MB. The **Sent** tab is not kept, since it can carry secrets
resolved from variables; send the request again to see it.

### Previous responses

`<space>h` (or `:history`) lists the previous responses of the request with their time, size
and tests; Enter shows one in the response pane. `<space>d` (or `:diff`) compares the
response on screen with another one, line by line: `-` is the older, `+` the newer. It
compares bodies, or headers when the **Headers** section is open. `:history clear` forgets
them. Bodies over 512 KB are cut in the history.

### Cookies

Cookies from responses are sent back automatically and kept between sessions. `<space>C`
(or `:cookies`) opens them in the editor, as one list per host:

```yaml
api.example.com:
  - session=abc123; Path=/; Secure; HttpOnly
  - theme=dark; Path=/; Expires=Fri, 01 Jan 2027 00:00:00 GMT
```

Change, add or remove lines and save with `:w`: they are used from the next request on.
`:clearcookies` forgets all of them. `lazypost run` starts without cookies.
