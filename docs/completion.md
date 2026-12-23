# Autocomplete

Suggestions appear while you type in the built-in editor (`i`), in the `:` command line and in
the prompts that ask for a path or a message. They come from the place where the cursor is, from
your own workspace and from the last response of the request.

## Keys

| Key | Action |
| --- | --- |
| `<C-n>` `<C-p>` or the arrows | choose |
| `<Tab>` `<C-y>` | accept |
| `<CR>` | accept, when the list has a closed set of answers or you chose an item |
| `<C-e>` | close the list |
| `<C-Space>` | open the list, even on an empty line |
| `<Esc>` | close the list and leave insert mode |

A click accepts a suggestion and the wheel moves through the list. In the command line and in
prompts `<S-Tab>` also goes back, and `<CR>` runs what you typed unless you chose an item.

In free text, such as a URL, `<CR>` starts a new line until you choose something, so typing is
never hijacked. Some terminals do not send `<C-Space>`: `<C-n>` opens the list too.

Letters do not have to be together: `hdr` finds `headers`. An accepted suggestion can be undone
with `u` and repeated with `.`.

`:set nocomplete` keeps the list closed until you ask for it with `<C-Space>`, and
`:set complete` brings it back. The choice is saved.

## In the YAML

| Where | What is suggested |
| --- | --- |
| keys | the fields valid at that level that are not there yet, with their documentation; the value or the nested block is prepared for you |
| `method`, booleans, auth options | the accepted values |
| `headers` | header names, and the usual values of each one |
| `path_vars` | the `:names` in the URL |
| `query`, `body.json`, `body.form` | the keys and values other requests of the workspace use |
| `url` | the URLs of the workspace |
| `body.file`, `protos`, certificates, `"@..."` in multipart | files and folders |
| environment files | names the other environments have and this one does not |
| `{{` in any value | variables with their value and origin, dynamic ones (`$uuid`, `$randomEmail`) and `$env.` |

Quotes are added when YAML needs them: choosing `base_url` after `url: {{` writes
`url: "{{base_url}}"`.

## In the scripts

Scripts know the Postman API and what each expression is:

- `pm.`, `pm.response.to.have.`, `pm.expect(...).to.be.`, `console.`, `CryptoJS.`, `_.`, and
  the methods of text, lists, dates and promises, with their arguments and documentation;
- **the fields of the last response**: after `pm.response.json().` come the real keys, with the
  value they had. It follows variables (`const body = pm.response.json()`), destructuring,
  `for ... of`, and callbacks such as `items.map((item) => item.`;
- names inside quotes: variables in `pm.environment.get("`, headers in
  `pm.response.headers.get("`, JSON paths in `jsonBody("`, requests in `setNextRequest("`,
  modules in `require("`, cookies in `pm.cookies.get("`;
- your own variables, and snippets at the start of a line: `testStatus`, `testFields`,
  `saveValue`, `sendRequest` and others, filled with the status and the fields of the last
  response.

Send the request once so there is a response to learn from.

## In the command line

Command names with what they do, and their arguments: environments, themes, languages of `:code`,
workspaces, variables, folders and files.
