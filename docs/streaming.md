# Streaming: SSE, WebSocket and gRPC

The scheme of the URL chooses the protocol. Variables, auth, headers, cookies, proxy,
certificates and scripts work the same way in all of them.

| URL | |
|---|---|
| `http://`, `https://` | plain HTTP, and server-sent events when the server answers with them |
| `ws://`, `wss://` | WebSocket |
| `grpc://`, `grpcs://` | gRPC, without and with TLS |

While a stream is open the response pane shows each message as it arrives, with `→` for sent,
`←` for received and the time since the start. The pane follows the last line; move the cursor
up to stay where you are and press `G` to follow again.

| Key or command | |
|---|---|
| `<CR>` on the open request | write a message, and keep writing until `<Esc>` |
| `:send TEXT` | send one message; `{{variables}}` work |
| `:finish` | end the sending side of a gRPC stream |
| `<C-c>` | stop the stream, keep what was received and run the post script |

## Server-sent events

Nothing to configure: a `text/event-stream` or newline-delimited JSON response (`application/x-ndjson`,
`application/jsonl`) is shown message by message.

```yaml
name: Prices
url: "{{base_url}}/prices/live"
options:
  max_messages: 10
```

## WebSocket

```yaml
name: Chat
url: "wss://{{host}}/chat"
auth:
  bearer: "{{token}}"
messages:
  - { type: join, room: "{{room}}" }
  - plain text works too
```

`messages` are sent in order as soon as the connection opens. Binary messages are shown in Base64.

## gRPC

The path is the service, with its package, and the method.

```yaml
name: Create order
url: "grpc://{{host}}:50051/shop.v1.Orders/Create"
headers:
  x-tenant: acme
body:
  json: { id: a1, amount: 5 }
```

- The message is JSON in `body.json`, with the usual
  [protobuf mapping](https://protobuf.dev/programming-guides/json/).
- `headers` and `auth` are sent as metadata.
- The types come from server reflection. When the server does not offer it, point to the files:

```yaml
grpc:
  protos: [../protos/shop/v1/orders.proto]
  import_paths: [../protos]
```

- A URL without a method, such as `grpc://localhost:50051`, lists the services and methods.
- All four kinds of call work. For a client or bidirectional stream, put the messages in
  `messages`, or leave it out and write them by hand: `:finish` tells the server there are no more.
- The response shows the gRPC status by name (`OK`, `NOT_FOUND`...). `pm.response.code` is the
  closest HTTP status, and `pm.response.headers.get("grpc-status")` the original number.

## When a stream ends

| Option | |
|---|---|
| `max_messages` | stop after receiving this many |
| `timeout` | stop after this many seconds |

In the interface a stream stays open until you stop it, unless `timeout` is set. In `lazypost run`
and in the collection runner nobody is there to stop it, so `timeout` counts even when it is not
written (30 seconds). Reaching either limit is not an error.

## In scripts

`pm.response.messages` is the list of messages, each with `type` (`sent`, `received` or `note`),
`data`, `event` for server-sent events, and `time` in milliseconds.

```js
const received = pm.response.messages.filter((m) => m.type === "received");
pm.test("answers the join", () => {
  pm.expect(JSON.parse(received[0].data)).to.have.property("room");
});
```

`pm.response.text()` has the received messages, one per line (the raw stream for server-sent
events). Post scripts run once, when the stream ends.

## Limits

- The last 5,000 messages and 16 MiB of a stream are kept.
- Postman collections cannot hold these requests: an export keeps only the URL and the headers,
  with a warning. Code generation covers only plain HTTP.
- gRPC messages are not compressed.
