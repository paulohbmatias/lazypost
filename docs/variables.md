# Variables

Write `{{name}}` in any string of a request. Spaces inside the braces are ignored.

## Layers

Variables are looked up from the highest layer down:

| Layer | Source | Lifetime |
|---|---|---|
| `local` | `pm.variables.set()` in scripts | that run of the request |
| `data` | the current row of a [data file](cli.md#data-files) | that iteration |
| `request` | `vars:` in the request file | that request |
| `runtime` | `:set` in the app, `--var` in the CLI, the `set()` script shortcut | saved |
| `saved:env` | `pm.environment.set()` | saved for that environment |
| `env:<name>` | `envs/<name>.yaml` plus `envs/<name>.local.yaml` | while the environment is active |
| `folder:<name>` | `vars:` in `folder.yaml` | requests in that folder |
| `saved:collection` | `pm.collectionVariables.set()` | saved |
| `collection` | `vars:` in `lazypost.yaml` | always |
| `saved:globals` | `pm.globals.set()` | saved |
| `globals` | `globals.yaml` | always |

Saved layers live in `.lazypost/state.yaml`, out of git. A token stored by a login script
overrides a placeholder token in the environment file, only for that environment, and a
request can pin a value for itself with `vars:`.

When a script stores a variable that also exists in `runtime`, the `runtime` one is dropped,
so the newest value always wins.

`<leader>v` lists every variable with the layer it comes from. Saved variables can
be removed there with `d`, with `:unset name` or all at once with `:clearvars`.

`<leader>k` shows only the variables the current request uses, and `K` on a `{{name}}` shows
that one. See [Keys](keys.md#reveal-variables).

Values may reference other variables, for example `api: "{{base_url}}/v2"`; references are
resolved recursively up to eight levels deep.

## Dynamic values

| Placeholder | Value |
|---|---|
| `{{$uuid}}`, `{{$guid}}` | random UUID v4 |
| `{{$timestamp}}` | Unix time in seconds |
| `{{$timestampMs}}` | Unix time in milliseconds |
| `{{$isoTimestamp}}` | current UTC time, RFC 3339 |
| `{{$randomInt}}` | integer from 0 to 999 |
| `{{$env.NAME}}` | the process environment variable `NAME` |

## Missing variables

Unknown placeholders are left untouched in the request, reported as `missing vars` in the
Preview tab, in the Tests tab and in the CLI output, and drawn in red in the YAML tab.

## Resolution order inside a run

1. Collection `pre` script, then request `pre` script. Both see the request *before*
   substitution and may change it, so a pre script that calls `pm.environment.set("nonce", require("uuid").v4())` can be
   used by `{{nonce}}` in the same request.
2. Variables are substituted.
3. The request is sent.
4. Collection `post` script, then request `post` script.
5. Variables changed by the scripts are saved.

## Vault

Secrets that should not be in the YAML files can go in the vault: `:vault set NAME VALUE` in
the app, or `await pm.vault.set("NAME", value)` in a script. Use them as `{{vault:NAME}}`.
`:vault` lists the names and `:vault unset NAME` removes one.

The variables list and `pm.variables.toObject()` do not show vault values. They are still
visible in what is sent: the Resolved and Sent sections, and `K` on the placeholder.

The vault is the file `.lazypost/vault.yaml`: ignored by git and, on Linux and macOS,
readable only by you, but **not encrypted**. It is used by `lazypost run` as well.
