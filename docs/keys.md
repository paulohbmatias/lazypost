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
| `<C-o>` `<C-i>` | previous / next position, see [Jump list](#jump-list) |
| `H` `L` | previous / next open request tab |
| `[` `]`, `gT` `gt` | previous / next section of the request or response pane |
| `r` | send the request |
| `<C-c>` | cancel the request or run in progress; the last response stays |
| `i` | edit the request inside lazypost, see [Editing](#editing) |
| `e` | open the request in `$EDITOR` (in the request and response panes, where `e` is a motion: `gf` or `<space>E`); inside Neovim it opens there, see [Neovim](neovim.md) |
| `w` | toggle line wrap (in the request and response panes `w` is a word motion: use `<space>w`) |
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
| `A` | new folder in the folder under the cursor |
| `c`, `<F2>` | rename the request or folder: changes its `name:`, the file stays where it is |
| `m` | move the request or folder to another path |
| `D` | duplicate the request |
| `d` | delete the request file or the whole folder (asks first) |
| `R` | run the folder under the cursor |
| `/` | fuzzy find a request |

## Mouse and menus

| | |
|---|---|
| click | press buttons, choose requests, tabs and sections, place the cursor |
| double click | on text, select the word; on a request, keep it open as a tab |
| triple click | select the line |
| drag | select text (then `y`, or right click and **Copy the selection**) |
| drag a border | resize the explorer, or the request and response panes; saved per workspace |
| right click, `<space>m` | menu for the request, folder, tab or pane |
| click the logo, `<space>M`, `:menu` | main menu |
| middle click | close a tab |
| wheel | scroll what is under the pointer |

`:set nomouse` gives the mouse back to the terminal and is remembered; `:set mouse` takes it
again. Most terminals also select text natively with Shift+drag.

## Request and response panes

| Keys | Action |
|---|---|
| `h` `l` `0` | scroll left / right / back to the first column |
| `<C-e>` `<C-y>` | scroll one line |
| `<CR>` | send the request |

Request sections: **Overview** (query, headers, body, auth, scripts and variables as tables,
with known variables in cyan and missing ones in red), **YAML** (the file, with line numbers)
and **Resolved** (the request with every variable resolved, before scripts).

Response tabs: **Body** (pretty JSON with highlighting), **Headers**, **Tests**, **Console**, **Visual**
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
| `<space>T` | choose a color theme, with a live preview |
| `<space>W` | switch to a recent workspace |
| `<space>m` `<space>M` | menu for what is focused / main menu |
| `<space>I` | choose icons, see [themes and icons](themes.md#icons) |
| `<space>h` | previous responses of the request, Enter shows one |
| `<space>d` | compare the response with a previous one |
| `<space>C` | see and edit cookies |
| `<space>bd` | close the tab |
| `<space>bo` | close the other tabs |
| `<space>bp` | keep the request open as a tab, or unpin it |
| `<space>bn` `<space>bb` | next / previous tab |
| `<space>v` | variables |
| `<space>k` | values of the variables used by this request |
| `<space>n` | new request |
| `<space>c` | copy as curl |
| `<space>i` | import a curl command or Postman JSON from the clipboard |
| `<space>x` | export the collection to Postman |
| `<space>w` | toggle wrap |
| `<space>l` | reload the workspace |

## Goto, yank and fold

| Keys | Action |
|---|---|
| `gc` | edit `lazypost.yaml` inside lazypost |
| `ge` | edit the current environment file inside lazypost |
| `yy` | copy the pane content in the explorer; in the request and response panes it copies the line |
| `yA` | copy the whole pane (the raw body in the response pane) |
| `yc` | copy as curl |
| `yC` | copy as code: pick Python, JavaScript, Go, Java, C#, PHP, Ruby, Rust and others |
| `yP` | copy as a Postman collection |
| `yu` | copy the resolved URL |
| `yp` | copy the file path |

## Request and response panes

The request and response panes are read-only Vim buffers. Every motion of the
[editor](#editing) works there with a cursor, and nothing can change the text: keys that would
edit show `read-only here` instead.

| Keys | Action |
|---|---|
| `h` `j` `k` `l` `w` `b` `e` `f` `t` `%` `gg` `G` `H` `M` `L` `<C-d>` `<C-u>` | move, with counts |
| `v` `V`, then `y` | select and copy |
| `yy` `Y` `yiw` `yi"` `ya{` `y$` | copy a line, a word, a quoted string, an object |
| `/` `?` `n` `N` `*` `#` | search; matches inside folds open them |
| `s` + text + label | [jump](#jump) to any text on the screen |
| `za` `zo` `zc` | toggle, open or close the fold under the cursor |
| `zM` `zR` | close or open every fold |
| `<space>w`, `:set wrap`, `:set nowrap` | wrap long lines inside the pane |
| `gj` `gk` | move through a wrapped line one screen row at a time |
| `K` | open the value under the cursor in a window; on `{{name}}` it shows the value of the variable |
| `:120` | go to line 120 |
| `<CR>` `r`, `H` `L`, `[` `]` | send, switch request tabs, switch sections |
| `i` | edit the request; on the YAML section the editor opens on the cursor line |

The selection is painted while you extend it, and whatever you copy flashes green for a moment,
like in LazyVim. The bottom line then shows how much was copied and, for a single line, its text.

Folds follow the indentation, so they work for JSON, YAML and XML alike: a closed fold shows
its first line and `··· N lines`, and `yy` on it copies the whole block.

`K` is made for long values such as tokens. On a string it shows the string without quotes or
escapes, on a key it shows the value, and on an object or array it shows the whole block. The
window wraps the text so all of it fits, works like the panes (`v`, `y`, `yi"`, search) and
closes with `q` or `<Esc>`.

### Reveal variables

`K` on `{{base_url}}` shows its final value, with the variables inside it resolved, and the
layer it comes from. It works in the request pane, in the editor and in the `K` window.
`<space>k` lists every variable the request uses, including the ones in the URL bar and the ones
referenced by other variables, with their values; `(not defined)` marks the missing ones.
Nothing is masked in these windows, secrets included.

## Popups

| Popup | Keys |
|---|---|
| Finder and environment picker | type to filter, `<C-j>` `<C-k>` or arrows to move, `<CR>` to choose, `<Esc>` to close |
| Variables | `j` `k`, `K` or `<CR>` open the full value, `d` remove a runtime variable, `y` copy its value, `q` close |
| Runner | `j` `k`, `<CR>` open the result, `x` cancel, `r` run again, `q` close |
| Help | `j` `k` `<C-d>` `<C-u>` `g` `G`, `q` close |

## Commands

| Command | |
|---|---|
| `:q` | close the editor, or quit |
| `:w` `:wq` `:x` `:q!` `:e!` | save, save and close, discard, reload from disk (editor) |
| `:qa!` | quit even with unsaved changes |
| `:run`, `:r` | send the current request |
| `:runall [FILE] [N]`, `:ra` | run the whole collection, once per row of a CSV or JSON [data file](cli.md#data-files), or `N` times |
| `:runfolder [FILE] [N]`, `:rf` | the same for the folder under the cursor |
| `:visualize` | open the `pm.visualizer` page in the browser |
| `:vault [set NAME VALUE]` | list or add [secrets](variables.md#vault); `:vault unset NAME` removes one |
| `:env [name\|none]` | switch environment, or open the picker |
| `:workspace [PATH]`, `:ws` | open another workspace, or pick a recent one |
| `:bd` `:bo` | close the tab / close the other tabs |
| `:theme [NAME]`, `:colorscheme` | switch theme, or open the picker; see [themes](themes.md) |
| `:set NAME VALUE` | set a runtime variable |
| `:unset NAME` | remove a runtime variable |
| `:vars` | list variables |
| `:new PATH` | create `PATH.yaml` from a template and open it |
| `:e [PATH]` | edit the current request or any workspace file inside lazypost |
| `:ext [PATH]` | open it in `$EDITOR` instead |
| `:delete` | delete the request under the cursor |
| `:rename [NAME]`, `:move [PATH]`, `:duplicate` | rename, move or duplicate the request or folder |
| `:mkdir PATH` | create a folder |
| `:icons [nerd\|unicode]` | choose the icon set |
| `:set mouse`, `:set nomouse` | use the mouse, or leave it to the terminal |
| `:s/OLD/NEW/`, `:%s/OLD/NEW/g` | [replace text](#replace) in the editor |
| `:registers`, `:marks` | list registers and macros, or marks |
| `:curl` | copy as curl |
| `:code [LANGUAGE]` | copy as code |
| `:postman` | copy as a Postman collection |
| `:import [PATH]` | import a file, or the clipboard without `PATH` |
| `:export [PATH]` | export the collection, the active environment and the globals to Postman |
| `:save PATH` | write the response body to a file |
| `:wrap` | toggle wrap |
| `:reload` | reload the workspace |
| `:clearvars` | remove every saved variable |
| `:history [clear]`, `:diff` | previous responses, or forget them / compare |
| `:cookies` | see and edit cookies |
| `:clearcookies` | forget cookies |
| `:send [TEXT]` | send a message to the open [stream](streaming.md) |
| `:finish` | end the sending side of the stream |
| `:cancel` | stop the request or run in progress |
| `:signout` | forget the OAuth 2 tokens |
| `:N` | go to line `N` |

The command line supports `<C-a>` `<C-e>` `<C-u>` `<C-w>`, arrows, `<Home>` and `<End>`.

## Editing

`i` turns the request pane into a Vim editor for the request file. `:e PATH`, `gc`, `ge`
and new requests (`a`, `:new`) open the same editor. The pane title shows the file and `[+]`
while there are unsaved changes; the bottom border validates the YAML as you type, with
`✓ valid` or the exact error, such as an unknown field.

| Keys | Action |
|---|---|
| `h` `j` `k` `l`, arrows | move |
| `w` `b` `e` `W` `B` `E` `ge` | words |
| `0` `^` `$` `g_` | line start, first non-blank, line end |
| `gg` `G` `5G` `{` `}` `%` | file, line number, paragraph, matching bracket |
| `f` `t` `F` `T` `;` `,` | find a character on the line |
| `H` `M` `L`, `<C-d>` `<C-u>` `<C-f>` `<C-b>` `<C-e>` `<C-y>`, `zz` `zt` `zb` | screen motions and scrolling |
| `i` `a` `I` `A` `o` `O` | insert |
| `d` `c` `y` `>` `<` `gu` `gU` `g~` + motion or text object | operators, for example `dw` `ci"` `yap` `>j` `gUiw` |
| `dd` `cc` `yy` `>>` `<<` `D` `C` `Y` `x` `X` `S` | line and shortcut forms |
| `iw` `aw` `iW` `i"` `a'` `` i` `` `i(` `ib` `i{` `iB` `i[` `i<` (and `a…`) | text objects |
| `p` `P` | paste after / before |
| `r` `~` `J` | replace a character, toggle case, join lines |
| `u` `<C-r>` `.` | undo, redo, repeat the last change |
| `v` `V` | visual and visual line mode, then `d` `c` `y` `>` `<` `u` `U` `~` `r` `J` `p` `o` |
| `/` `?` `n` `N` `*` `#` | search (smart case, wraps around) |
| `s` + text + label | [jump](#jump) to any text on the screen; `cl` changes a character |
| `<C-s>`, `:w` | save |
| `:wq` `:x` `ZZ` | save and close |
| `:q` `ZQ` `:q!` `:e!` | close, discard changes, reload from disk |

Counts work everywhere (`3dd`, `2d3w`, `5.`). In insert mode `<CR>` and `o` keep the
indentation and indent after `key:`, `- key:` and block markers such as `|`, `<Tab>` inserts
two spaces and `<BS>` removes them together, `<C-w>` deletes a word and `<C-u>` the line.
Text pasted from the terminal is inserted as it is, without re-indenting.

Suggestions appear while you type: `<Tab>` accepts, `<C-n>`/`<C-p>` choose, `<C-e>` closes and
`<C-Space>` opens. See [Autocomplete](completion.md).

Yanks and deletes go to the system clipboard, and `p` pastes what you copied elsewhere,
like `clipboard=unnamedplus` in Neovim.

The editor folds too: `za` `zo` `zc` `zM` `zR` fold YAML blocks, and `dd` on a closed fold
deletes the whole block. With wrap on, long lines wrap inside the editor and `gj` `gk` move
through them.

## Registers, marks and macros

| Keys | Action |
|---|---|
| `"ayy`, `"ap` | copy into register `a`, paste from it; works with every `y`, `d`, `c` and `p` |
| `"Ayy` | append to register `a` |
| `"0p` | paste the last text that was copied, even after deleting something |
| `"_dd` | delete without touching the clipboard |
| `ma`, `` `a ``, `'a` | set mark `a`, go to it, go to its line; `d'a` deletes up to it |
| ``` `` ``` | go back to where the last jump started |
| `qa` ... `q` | record macro `a` |
| `@a`, `5@a`, `@@` | play it, play it five times, play the last one again |

Named registers and macros are shared by the panes and the editor until lazypost closes, so
`"ayi"` in a response and `"ap` in the request works. A named register does not change the
system clipboard. Macros record and play only in the editor, include searches and
replacements, stop at the first movement that fails and are undone with one `u`. Marks live
in the pane where they were set and move along with the text.

## Replace

`:s/OLD/NEW/` replaces the first match in the current line. In front of it goes the range:
`:%s` for the whole file, `:2,5s`, `:.,$s`, `:'a,'bs` between marks. Pressing `:` with a
selection fills in `'<,'>`.

- Flags: `g` every match in the line, `i` ignore case, `n` only count.
- `OLD` is a regular expression as in `\v` patterns: `(a|b)+` needs no backslashes. Empty,
  it is the last search.
- In `NEW`, `&` is the whole match, `\1` to `\9` are the groups, `\n` breaks the line.
- Any punctuation can be the separator: `:s#/v1/#/v2/#`.

## Jump

`s` works like flash.nvim in LazyVim, in the request and response panes, in the `K` window and
in the editor. Type the beginning of the text you want: the rest of the screen dims and every
match gets a letter. Press that letter and the cursor lands there.

- `<CR>` goes to the next match, `<BS>` corrects the text and `<Esc>` cancels.
- A letter that could continue your text is never used as a label, so keep typing to narrow down.
- Lowercase text ignores case; an uppercase letter makes it exact.
- After `v` it extends the selection, and after an operator it is the target: `ys`, `ds`, `cs`.
  Jumps are not repeated by `.`.
- It only reaches what is visible. Use `/` for the rest of the text.

## Jump list

`<C-o>` goes back to where you were and `<C-i>` goes forward again, like in Neovim, across the
whole app: requests, request and response panes, sections, and files open in the editor. The
cursor returns to the same line and column. Counts work: `3<C-o>`.

- A position is recorded when you change request, section or file, and on long motions: `gg`
  `G` `{` `}` `%` `H` `M` `L` `/` `n` `N` `*` `#` `s` and `:120`. In the panes, where `H` and
  `L` switch tabs, only the others apply. Moving with `j` and `k` in the explorer records nothing.
- Going back and then jumping somewhere else starts a new path from there, and the positions
  ahead are dropped. The list keeps the last 100 positions and starts empty in each session.
- With unsaved changes in the editor, a jump that would leave the file is refused.
- Many terminals send the same code for `<C-i>` and `<Tab>`. There, `<Tab>` goes forward while
  there is a newer position, and changes pane otherwise. Once lazypost sees a real `<C-i>`,
  `<Tab>` only changes panes. `<C-j>` and `<C-k>` always change panes.

## Clipboard

lazypost copies to the system clipboard on Windows, macOS, X11 and Wayland. Over SSH, or
on a Linux machine without a desktop, it copies through the terminal with the OSC 52
escape sequence instead, so `yy` and `yc` land on the clipboard of the computer you are
typing on. Windows Terminal, WezTerm, kitty, Alacritty, iTerm2, foot and tmux
(`set -g set-clipboard on`) support it; the status line says `copied ... through the
terminal` when this path is used.

A terminal does not let programs read its clipboard, so in those sessions `p` pastes the
last text copied inside lazypost. To bring text from elsewhere, paste it with the
terminal (`Ctrl+Shift+V` or the right button): in the editor it is inserted, and anywhere
else a curl command or Postman JSON is imported, like `<space>i`.

On Windows a paste reaches programs as keystrokes. lazypost tells it from typing by
comparing the keys with the clipboard and by how fast they arrive, so pasted text is not
run as commands and keeps its shape, emoji included.

`LAZYPOST_CLIPBOARD=system` or `LAZYPOST_CLIPBOARD=osc52` overrides the choice.

The editor stays open while you move to other panes with `<C-h>` `<C-j>` `<C-l>` or use the
leader: `<space>r` saves and sends the request. Moving to another request closes the editor
when there is nothing to save. `q` and `:qa` refuse to quit with unsaved changes.

## External editor

`e` suspends the interface and opens the file with the first editor found in
`$LAZYPOST_EDITOR`, `$VISUAL`, `$EDITOR`, then `nvim`, `vim` and `notepad` on Windows or
`nano` and `vi` elsewhere. The workspace reloads when the editor exits. Arguments are
allowed, for example `EDITOR="code --wait"`.
