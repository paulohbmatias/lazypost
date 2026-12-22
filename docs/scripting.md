# Scripting

Scripts are JavaScript, run by an embedded [QuickJS](https://bellard.org/quickjs/) engine
(ES2023: `async`/`await`, classes, destructuring, template strings) inside a sandbox that
reproduces the Postman one. Scripts written for Postman run unchanged: `pm.*`, chai
assertions, `pm.sendRequest`, the bundled libraries and the legacy globals all work.

Scripts live in the request file, or in `lazypost.yaml` to run for every request (the
collection script runs first, as in Postman).

```yaml
scripts:
  pre: |
    pm.request.headers.add({ key: "X-Signature", value: CryptoJS.SHA256(pm.request.url.toString()).toString() });
  post: |
    pm.test("ok", () => pm.response.to.have.status(200));
    pm.environment.set("token", pm.response.json().token);
```

| lazypost | Postman |
|---|---|
| `scripts.pre` | Pre-request Script (`pm.info.eventName` is `prerequest`) |
| `scripts.post` | Tests, also called Post-response (`pm.info.eventName` is `test`) |

Copying a script from Postman: paste it under `pre: |` or `post: |`, indented by two spaces.

## Sandbox

| Global | |
|---|---|
| `pm` | the Postman API, see below |
| `console.log`, `info`, `warn`, `error`, `debug` | write to the Console tab (and `lazypost run -v`) |
| `require(name)` | `lodash`, `crypto-js`, `moment`, `uuid`, `chai`, `ajv`, `tv4`, `atob`, `btoa` |
| `_`, `CryptoJS`, `tv4` | lodash, crypto-js and tv4 without `require` |
| `atob`, `btoa` | Base64 |
| `setTimeout`, `setImmediate`, `clearTimeout` | timers, the script waits for them |
| `expect`, `assert` | chai, same as `pm.expect` |

Top-level `await` works. The bundled libraries are lodash 4.17.21, crypto-js 4.2.0 and
moment 2.30.1, unmodified. `ajv` and `tv4` are compatible validators covering the common
JSON Schema keywords (`type`, `required`, `properties`, `items`, `enum`, `const`,
`minimum`/`maximum`, `minLength`/`maxLength`, `pattern`, `minItems`/`maxItems`,
`additionalProperties: false`, `allOf`/`anyOf`/`oneOf`).

## pm

| Member | |
|---|---|
| `pm.test(name, fn)` | record a test; `fn` may be `async` or take a `done` callback |
| `pm.test.skip(name, fn)` | record nothing, log that the test was skipped |
| `pm.expect(value)` | chai BDD assertion |
| `pm.environment` | variables of the active environment |
| `pm.collectionVariables` | variables of the collection |
| `pm.globals` | global variables |
| `pm.vault` | secrets: `get`, `set` and `unset`, all asynchronous, see [Vault](variables.md#vault) |
| `pm.variables` | `get` sees every layer; `set` only lasts for this request |
| `pm.request` | the request, editable in pre scripts |
| `pm.response` | the response, in post scripts |
| `pm.cookies` | cookies set by the response: `get`, `has`, `toObject` |
| `pm.sendRequest(request, callback)` | send another request, see below |
| `pm.execution.setNextRequest(name)` | choose the next request in the runner, `null` stops it |
| `pm.execution.skipRequest()` | in a pre script, do not send the request |
| `pm.info` | `requestName`, `requestId`, `eventName`, `iteration`, `iterationCount` |
| `pm.iterationData` | the current row of the [data file](cli.md#data-files): `get`, `has`, `toObject` |
| `pm.visualizer.set(template, data)` | show an HTML page made with Handlebars, see below |

Each variable scope has `get`, `set`, `unset`, `has`, `clear`, `toObject` and
`replaceIn(text)` (resolves `{{placeholders}}`). Values are stored as strings: numbers and
booleans become their text, objects become JSON.

Each scope reads its YAML file and what scripts stored in it, and `set` stores the value for
the next runs without changing the file (see [variables.md](variables.md)).
`pm.environment` also sees `:set` and `--var` values. The shortcuts `get`, `set`, `has` and
`unset` work on every scope: `get` finds the value that wins, `unset` removes every saved one.

### pm.visualizer

```js
pm.visualizer.set(
  `<table>
    <tr><th>Name</th><th>Email</th></tr>
    {{#each users}}<tr><td>{{name}}</td><td>{{email}}</td></tr>{{/each}}
  </table>`,
  { users: pm.response.json() }
);
```

The **Visual** section of the response draws the page as text, with tables, lists and
headings. `:visualize` opens it in the browser, where styles, images and scripts work and
`pm.getData(callback)` returns the data.

### pm.request

| Member | |
|---|---|
| `method` | string, assignable |
| `url` | `toString()`, `getHost()`, `getPath()`, `getPathWithQuery()`, `getQueryString()`, `update(text)` |
| `url.query` | property list of query parameters, `addQueryParams`, `removeQueryParams` |
| `headers` | property list, case insensitive |
| `addHeader`, `upsertHeader`, `removeHeader` | header shortcuts |
| `body.raw` | body as text, assignable; `body.update(text)` |

Property lists have `get`, `has`, `one`, `all`, `toObject`, `count`, `each`, `map`,
`filter`, `find`, `add({ key, value })`, `upsert({ key, value })`, `remove(name)` and
`clear`.

Pre scripts run before variables are substituted, so `pm.request.url.toString()` still
contains `{{placeholders}}`. Replacing the body with `body.raw` keeps the content type of the
original body. In post scripts `pm.request` describes what was actually sent.

### pm.response

| Member | |
|---|---|
| `code` | status code |
| `status` | reason phrase, such as `Not Found` |
| `headers` | property list: `get("content-type")`, `has`, `toObject` |
| `json()`, `text()` | body |
| `responseTime` | milliseconds |
| `responseSize`, `size()` | bytes |
| `cookies` | same as `pm.cookies` |
| `messages` | messages of a [stream](streaming.md#in-scripts) |

### Assertions

`pm.expect` is a chai-compatible implementation:

- chains: `to be been is that which and has have with at of same but does still also`
- flags: `not deep own nested any all ordered`
- `equal eql above below least most within closeTo a an include contain lengthOf property
  ownProperty nestedProperty keys members oneOf match string instanceOf satisfy throw
  respondTo`
- properties: `ok true false null undefined NaN exist empty finite`

Response assertions, as in Postman:

```js
pm.response.to.have.status(201);
pm.response.to.have.status("Created");
pm.response.to.be.ok;
pm.response.to.be.success;
pm.response.to.be.clientError;
pm.response.to.be.notFound;
pm.response.to.be.json;
pm.response.to.have.header("Content-Type", "application/json");
pm.response.to.have.body(/created/);
pm.response.to.have.jsonBody("user.id", 7);
pm.response.to.have.jsonSchema(schema);
pm.expect(pm.response).to.have.status(200);
```

`assert` follows chai's assert style: `assert.equal`, `strictEqual`, `deepEqual`, `isTrue`,
`isArray`, `include`, `lengthOf`, `property`, `throws` and the rest of the common ones.

## Tests

```js
pm.test("status is 200", () => {
  pm.response.to.have.status(200);
});

pm.test("lists users", () => {
  const users = pm.response.json().users;
  pm.expect(users).to.be.an("array").with.lengthOf(3);
  pm.expect(users[0]).to.include({ active: true });
});

pm.test("token works", async () => {
  const me = await pm.sendRequest({ url: pm.environment.get("base_url") + "/me" });
  pm.expect(me.code).to.equal(200);
});
```

A test fails when its function throws or returns a rejected promise. Results appear in the
Tests tab, in the response summary (`✓ 3/3`), in the explorer (a red `✗` next to the status)
and in the runner. An error outside `pm.test` stops the script and is reported with its line
number.

The legacy style also works:

```js
const data = JSON.parse(responseBody);
tests["status is 200"] = responseCode.code === 200;
tests["has id"] = data.id !== undefined;
postman.setEnvironmentVariable("id", data.id);
```

Legacy globals: `tests`, `responseBody`, `responseCode`, `responseHeaders`, `responseTime`,
`responseCookies`, `request`, `environment`, `globals`, `iteration`, `data` and `postman`
(`setEnvironmentVariable`, `getEnvironmentVariable`, `clearEnvironmentVariable`,
`setGlobalVariable`, `getGlobalVariable`, `setNextRequest`, `getResponseHeader`,
`getResponseCookie`).

## Sending requests from a script

```js
pm.sendRequest({
  url: pm.environment.get("auth_url") + "/token",
  method: "POST",
  header: { "Content-Type": "application/json" },
  body: { mode: "raw", raw: JSON.stringify({ client_id: pm.environment.get("client_id") }) }
}, (err, res) => {
  pm.environment.set("token", res.json().access_token);
});

const res = await pm.sendRequest(pm.environment.get("base_url") + "/health");
```

`request` is a URL string or an object with `url`, `method`, `header` (object, array of
`{ key, value }` or `"Name: value"` lines) and `body` with `mode` `raw`, `urlencoded`,
`formdata` or `graphql`. Without a callback it returns a promise. The request shares the
cookie jar and the timeout, redirect and TLS options of the workspace.

## Controlling the runner

```js
if (pm.response.json().hasMore) {
  pm.execution.setNextRequest("List page");
} else {
  pm.execution.setNextRequest(null);
}
```

`setNextRequest` takes a request name (case insensitive when there is no exact match) and
works in the collection runner and in `lazypost run`. An unknown name ends the run. A run is
stopped after 10,000 requests to break endless loops. `pm.execution.skipRequest()` in a pre
script marks the request as skipped and sends nothing.

## Chaining requests

```yaml
name: Login
method: POST
url: "{{base_url}}/login"
body:
  json: { username: "{{user}}", password: "{{$env.API_PASSWORD}}" }
scripts:
  post: |
    pm.environment.set("token", pm.response.json().token);
```

```yaml
name: Profile
url: "{{base_url}}/me"
auth:
  bearer: "{{token}}"
```

Stored variables survive restarts (they are saved in `.lazypost/state.yaml`). In the
collection runner each request sees the variables set by the previous ones.

## Differences from Postman

- `unset` and `clear` remove what scripts stored; a variable written in a YAML file stays.
- The vault is a private file, not an encrypted store, and scripts read it without asking.
- Not available: `pm.require` for Postman package libraries, Node modules other than the
  bundled ones (`fs`, `buffer`, `stream`), and `xml2Json` / `cheerio`.
- Scripts cannot read files or open sockets except through `pm.sendRequest`.
- A script is stopped after 60 seconds without returning to lazypost, with 256 MiB of
  memory at most; timers can wait 30 seconds in total.
