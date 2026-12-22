# Command line

```
lazypost [DIR] [--open FILE]  open the interface, optionally on one request
lazypost run [PATH] [OPTIONS] run requests headlessly
lazypost init [DIR]           create an example workspace
lazypost import FILE...        import Postman collections, environments, globals or curl
lazypost export postman [DIR]  write a Postman collection (and environments)
lazypost export curl FILE      print a request as a curl command
lazypost curl FILE [-e ENV]    same as export curl
lazypost docs [NAME]           list the guides or read one
```

Without `DIR`, lazypost uses the nearest folder (current or parent) with a
`lazypost.yaml`, or the current folder. `--open FILE` selects that request on start, and its
workspace is used when no `DIR` is given.

## run

`PATH` is a workspace, or a request file or folder inside one: `lazypost run api/auth/login.yaml`
runs just that request, with the workspace's variables and environments.

| Option | |
|---|---|
| `-e, --env NAME` | environment, defaults to the saved one or `default_env` |
| `-r, --request TEXT` | only run requests whose path or name contains `TEXT`, repeatable |
| `--var KEY=VALUE` | set a runtime variable, repeatable |
| `-v, --verbose` | print script logs |
| `--state` | read and write `.lazypost/state.yaml`, off by default so runs are reproducible |
| `--bail` | stop at the first failing request |
| `-d, --data FILE` | run once per row of a CSV or JSON file, see below |
| `-n, --iterations N` | run `N` times |
| `--junit FILE` | write a JUnit XML report, for CI |

Requests run in explorer order and share cookies and runtime variables, so a login request
can feed the next ones.

```
$ lazypost run -e prod -r auth
lazypost Shop API env: prod
✓ POST    Login  200 OK 212 ms
    ✓ token stored
✓ GET     Who am I  200 OK 98 ms
    ✓ authenticated

2 requests, 0 failed · tests 2 passed, 0 failed · 318 ms
```

Exit codes: `0` when every request succeeded and every test passed, `1` when something
failed, `2` for usage or workspace errors. Colors are disabled when the output is not a
terminal or when `NO_COLOR` is set.

### Data files

Each row of the file is one pass over the requests, with its columns as variables
(`{{user}}`) and in `pm.iterationData`:

```
$ cat users.csv
user,password
ana,one
lia,two

$ lazypost run auth -d users.csv
```

- CSV has a header line; the separator may be a comma, a semicolon or a tab. Every value is
  text.
- JSON (`.json`) is an array of objects and keeps numbers and booleans in
  `pm.iterationData`.
- With `-n` above the number of rows, the last row repeats. `-n` alone just repeats the run.
- `pm.execution.setNextRequest(null)` ends the current iteration and goes on to the next.

In the app, `:runall users.csv`, `:runall 5` and `:runfolder users.csv 10` do the same, with
paths relative to the workspace.

### JUnit

`--junit report.xml` writes one test suite per request sent, and one test case per
`pm.test`. A request without tests is one case, so a refused connection also shows up.

## import

```
lazypost import [FILE|-]... [--curl COMMAND] [--into DIR]
```

Detects the format of each file: a Postman collection (v2.0 or v2.1), environment or
globals export, or one or more curl commands. `-` reads standard input. Without `--into`
the current workspace is used. See [import-export.md](import-export.md).

## export

| Command | |
|---|---|
| `export postman [DIR]` | write `<name>.postman_collection.json` in the workspace |
| `-o, --output FILE` | where to write the collection; environments go next to it |
| `-e, --env NAME` | also export this environment, repeatable |
| `--all-envs` | export every environment |
| `--globals` | export `globals.yaml` as `globals.postman_globals.json` |
| `export curl FILE [-e ENV]` | print the request as a curl command |

## In CI

```yaml
- run: cargo install --git https://github.com/paulohbmatias/lazypost
- run: lazypost run api-tests -e staging --var api_key=${{ secrets.API_KEY }}
```

## docs

Every guide is built into the binary, so it works offline whatever way lazypost was
installed.

```sh
lazypost docs                  list the guides
lazypost docs keys             read one; a prefix works too (lazypost docs script)
lazypost docs keys | grep yank pipe it like any text
lazypost docs --write DIR      save README.md and docs/ as Markdown files
```

On a terminal the guide opens in `$PAGER`, or `less -R` when it is not set. The Linux
installer also copies the guides to `~/.local/share/doc/lazypost`, so you can open them
in your editor, for example `nvim ~/.local/share/doc/lazypost/docs/keys.md`.
