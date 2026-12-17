# Keys and commands

The layout has three panes: the explorer on the left, the request on the top right and the
response on the bottom right. Keys follow Vim and LazyVim conventions. Press `?` inside the
app for the same list, generated from the keymap itself.

Any motion accepts a count: `5j`, `3<C-d>`, `2gt`.

## Global

| Keys | Action |
|---|---|
| `j` `k` `↓` `↑` | move down / up |
| `<C-d>` `<C-u>` | half page down / up |
| `<C-f>` `<C-b>` | page down / up |
| `gg` `G` | top / bottom |
| `<C-h>` `<C-l>` `<C-k>` `<C-j>` | focus explorer / detail / request / response |
| `<Tab>` `<S-Tab>` | next / previous pane |
| `H` `L`, `gT` `gt` | previous / next tab of the request or response pane |
| `r` | send the request |
| `e` `i` | open the request in `$EDITOR` |
| `w` | toggle line wrap |
| `/` `n` `N` | search, next match, previous match (`<Esc>` clears) |
| `:` | command line |
| `?` | help |
| `q` | quit |

## Explorer

| Keys | Action |
|---|---|
| `h` `l` | close folder or go to parent / open folder or focus the request |
| `<CR>` | toggle folder, or send the request |
| `o`, `za` `zo` `zc` | toggle / open / close folder |
| `zM` `zR` | close / open every folder |
| `a` | new request in the folder under the cursor |
| `d` | delete the request file (asks first) |
| `R` | run the folder under the cursor |
| `/` | fuzzy find a request |

## Request and response panes

| Keys | Action |
|---|---|
| `h` `l` `0` | scroll left / right / back to the first column |
| `<C-e>` `<C-y>` | scroll one line |
| `<CR>` | send the request |

Request tabs: **YAML** (the file, with known variables in cyan and missing ones in red) and
**Preview** (the request with every variable resolved, before scripts).

Response tabs: **Body** (pretty JSON with highlighting), **Headers**, **Tests**, **Console**
(script logs) and **Sent** (exactly what went over the wire).

## Leader (`<space>`)

A which-key popup lists the options after `<space>`, `g`, `y` and `z`.

| Keys | Action |
|---|---|
| `<space><space>` `<space>f` | find request |
| `<space>r` | send request |
| `<space>R` | run the whole collection |
| `<space>t` | reopen the last run |
| `<space>e` | toggle the explorer |
| `<space>s` | select environment |
| `<space>v` | variables |
| `<space>n` | new request |
| `<space>c` | copy as curl |
| `<space>i` | import a curl command or Postman JSON from the clipboard |
| `<space>x` | export the collection to Postman |
| `<space>w` | toggle wrap |
| `<space>l` | reload the workspace |

## Goto, yank and fold

| Keys | Action |
|---|---|
| `gc` | edit `lazypost.yaml` |
| `ge` | edit the current environment file |
| `yy` | copy the pane content (the raw body in the response pane) |
| `yc` | copy as curl |
| `yP` | copy as a Postman collection |
| `yu` | copy the resolved URL |
| `yp` | copy the file path |

## Popups

| Popup | Keys |
|---|---|
| Finder and environment picker | type to filter, `<C-j>` `<C-k>` or arrows to move, `<CR>` to choose, `<Esc>` to close |
| Variables | `j` `k`, `d` remove a runtime variable, `y` copy its value, `q` close |
| Runner | `j` `k`, `<CR>` open the result, `x` cancel, `r` run again, `q` close |
| Help | `j` `k` `<C-d>` `<C-u>` `g` `G`, `q` close |

## Commands

| Command | |
|---|---|
| `:q` | quit |
| `:run`, `:r` | send the current request |
| `:runall`, `:ra` | run the whole collection |
| `:env [name\|none]` | switch environment, or open the picker |
| `:set NAME VALUE` | set a runtime variable |
| `:unset NAME` | remove a runtime variable |
| `:vars` | list variables |
| `:new PATH` | create `PATH.yaml` from a template and open it |
| `:e [PATH]` | edit the current request or any workspace file |
| `:delete` | delete the request under the cursor |
| `:curl` | copy as curl |
| `:postman` | copy as a Postman collection |
| `:import [PATH]` | import a file, or the clipboard without `PATH` |
| `:export [PATH]` | export the collection, the active environment and the globals to Postman |
| `:save PATH` | write the response body to a file |
| `:wrap` | toggle wrap |
| `:reload` | reload the workspace |
| `:clearvars` | remove every runtime variable |
| `:clearcookies` | forget cookies |
| `:N` | go to line `N` |

The command line supports `<C-a>` `<C-e>` `<C-u>` `<C-w>`, arrows, `<Home>` and `<End>`.

## Editor

`e` suspends the interface and opens the file with the first editor found in
`$LAZYPOST_EDITOR`, `$VISUAL`, `$EDITOR`, then `nvim`, `vim` and `notepad` on Windows or
`nano` and `vi` elsewhere. The workspace reloads when the editor exits. Arguments are
allowed, for example `EDITOR="code --wait"`.
