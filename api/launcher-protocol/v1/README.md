# Launcher Protocol v1

Status: draft spec (2026-11-30). On 2026-12-01 the transport changed from a
loopback TCP connection to the product's standard input and standard output;
the messages did not change. No released program uses it yet. yckr (the
launcher) and the products KWYCKR (`kwyckr`), KYCKR (`kyckr`) and later BYCKR
(`byckr`) build on it.

This protocol connects the **launcher** (`yckr`) to a **product** that the
launcher started. The launcher uses it to ask the product for its status and
version, to learn when the product is ready, and to stop it. `schema.json`
defines every message. This file defines the rules that a schema cannot check:
order, time limits and process behavior.

It is a sibling of `api/engine-protocol/v1`. It keeps the same line format,
version check and error style, but it has other roles and other messages.

The key words MUST, MUST NOT, SHOULD and MAY mean what RFC 2119 says.

## 1. When it is used

- Only for long-running commands, where yckr stays the product's parent:
  `yckr --kw serve|dev|preview|start`, `yckr --k serve`, and the combined form
  `yckr --kw --k start|serve|dev|preview`.
- `yckr --kw preview --static` has no control link: it serves the files of an
  existing build and needs no supervision. yckr MUST NOT pass `--control` to it.
- Every other command (build, bundle, test, doctor, ...) replaces yckr with the
  product (exec), so it has no control link.
- A product that is started without `--control` MUST behave as before: it has
  no control link, and its standard input and standard output are the user's.

## 2. Transport

- The launcher starts the product with its standard input and standard output
  as pipes, and passes `--control stdio`. Standard error stays the user's
  terminal.
- The launcher writes to the product's standard input. The product writes to
  its standard output. No socket and no port is opened.
- The product's standard output carries protocol lines only. Logs, banners and
  crash messages go to standard error. The product MUST NOT write anything else
  to standard output, and nothing before `hello`. It SHOULD flush after each
  line.
- Each message is one JSON object, encoded in UTF-8, on one line, ended by
  `\n` (JSON Lines). A message MUST NOT contain a raw line break. A reader
  accepts `\r\n` as well.
- One line is at most 65,536 bytes, not counting the line end. When the
  product's line is longer, the launcher answers `message_too_large`, stops
  reading the product's standard output, and says so once. The product keeps
  running, and the launcher can still stop it.
- Every message has `protocol_version` and `kind`. Unknown fields are not
  allowed (`additionalProperties: false`).

## 3. The control token

- For every product it starts (also for every restart), the launcher makes a
  new token: 32 random bytes, encoded as base64url without padding (43
  characters).
- The launcher writes the token, followed by `\n`, as the **first line of the
  product's standard input**. The protocol messages from the launcher follow
  on the same standard input.
- The product sends the token back in `hello`. The launcher compares it in
  constant time.
- The token MUST NOT appear on a command line, in the environment, or in any
  log line, by either side. It is valid only for the product start it was made
  for.
- The first line on the product's standard output MUST be a `hello` with the
  right token. Otherwise the launcher answers `bad_token` (`not_ready` when the
  line is a message other than `hello`, `malformed_message` when it is not
  JSON), closes the product's standard input, and treats the start as failed.
  There is no second try for that product start.

## 4. Start and version check

1. The product sends `hello` as its first message: its name, version and
   commit, its process id, the token, and `supported_versions`, the list of
   every major protocol version it can speak.
2. The launcher checks the token first (section 3). Then it picks the highest
   version that both sides support.
   - If there is one, the launcher answers `ready` with that version in
     `protocol_version` and its own name and version.
   - If there is none, the launcher answers `error` with code
     `unsupported_protocol_version`, `request_id` null, and
     `details.supported_versions` set to its own list. It then closes the
     product's standard input, and treats the start as failed.
3. After `ready`, every message on both sides MUST carry the agreed
   `protocol_version`. A message with another version is answered with
   `protocol_version_mismatch` and is otherwise ignored.
4. `hello` and `ready` keep the same shape in every future major version. In
   `hello`, `protocol_version` is always 1: it names the shape of `hello`
   itself.
5. `commit` is left out when the product does not know its commit. The launcher
   then shows only the version.

## 5. Messages after the start

- **Status.** The launcher sends `request` with operation `status`, an empty
  `input`, and `deadline_ms`. The product answers with exactly one final
  message: a `response` with the same `request_id` and its status in `output`,
  or an `error` with the same `request_id`.
  - `status` is the only operation in v1. Any other operation gets
    `unknown_operation`.
  - `state` is one of `starting`, `ready`, `serving`, `restarting`, `stopping`
    and `failed`. `since_ms` is the time in this state.
  - `address`: the frontend's public URL (kwyckr) or the backend's loopback
    address (kyckr).
  - `linked`, `peer_version`, `peer_address`: kwyckr only. `linked` is true
    when its last authenticated call to the backend succeeded. `peer_version`
    and `peer_address` describe that backend.
- **Events.** The product sends `event` without being asked, every time its
  state changes. When it becomes able to serve, it MUST send `event` with state
  `ready` and its `address`. In the combined form, the launcher starts kwyckr
  only after kyckr's `ready` event.
- **Shutdown.** The launcher sends `shutdown` with `grace_ms`, and then closes
  the product's standard input (section 6).
- A line that is not JSON, or does not match `schema.json`, gets
  `malformed_message`. If the receiver cannot read a `request_id` from it,
  `request_id` is null.

## 6. Time limits

All times are in milliseconds and measured by the side that applies them.

| Rule | Limit | What happens |
| --- | --- | --- |
| Start: from the product's start to a valid `hello` | 60,000, or the seconds given with `yckr --start-limit <seconds>` (1 to 3,600) | The launcher closes the product's standard input, kills it after `grace_ms` + 1,000 if it is still running, and treats the start as failed. |
| Product wait for `ready`, after its `hello` | none of its own: the launcher's start limit holds | The product waits until the launcher answers or closes its standard input. When the input closes first, the start failed and the product exits. |
| Status: from the moment the product reads the request | `deadline_ms` (1 to 60,000; the launcher sends 2,000) | The product answers `deadline_exceeded` if it cannot answer in time. |
| Launcher wait for a status answer | `deadline_ms` | The launcher prints "<product> is not answering status" once, until the product answers again. It changes nothing else: only a process exit counts as a failure. |
| Poll interval | 5,000 | The launcher sends one `status` request every 5,000 ms, at most one in flight. |
| Shutdown: from the moment the product reads `shutdown` | `grace_ms` (0 to 60,000; the launcher sends 10,000) | The product takes no new work, reports `stopping`, finishes what it can, and exits with code 0. Standard input closing after `shutdown` does not shorten the grace time. |
| Launcher wait after `shutdown` | `grace_ms` + 1,000 | The launcher kills the product. |
| Standard input closes without `shutdown` | 1,000 | The product ends all work and exits with code 3. This also happens when the launcher dies, so no product is left behind. |
| The product's standard output ends | none | The launcher says once that the link closed and sends no more requests. It still watches the process and stops it with `shutdown`. |

## 7. Launcher rules

- **Stop.** The launcher stops a product by sending `shutdown`, then closing its
  standard input, then killing it after the waits in section 6. It does this
  on SIGINT and SIGTERM (Ctrl-C), and when it ends for any other reason.
- **Restart.** When a product exits without being asked to stop, the launcher
  starts it again after a wait: 500, 1,000, 2,000, 4,000, then 8,000 ms for
  every later restart. The wait goes back to 500 ms after the product has run
  for 60,000 ms. After 5 unexpected exits within 60,000 ms, the launcher gives
  up and exits with the product's last exit code (but see the combined form
  below). The wait that the launcher prints is the wait it really uses.
  - Every restart uses a new token.
  - kyckr is restarted with the same `--port`, so the frontend finds it at the
    same address.
- **Exit code.** When the product exits by itself and is not restarted, the
  launcher exits with the product's exit code. This is also true after a failed
  start: the launcher waits for the product to exit after it closed its standard
  input, and uses that exit code. A product that never sent `ready` in any run
  is not restarted. A product that was ready once is restarted even when a
  later run fails before `ready`.
- **Stop asked by the user.** When the launcher stops on SIGINT or SIGTERM
  (Ctrl-C), or when the product itself ends because of such a signal, the
  launcher exits with 0. This is also true while a product starts or while the
  launcher waits to restart it. When the product does not exit within the waits
  in section 6, the launcher kills it, says so once on standard error, and still
  exits with 0. A second SIGINT or SIGTERM during the stop kills the products at
  once, and the launcher exits with 130.
- **Combined form** (`yckr --kw --k <command>`): the launcher starts kyckr
  first, waits for its `ready` event, and then starts kwyckr. It supervises
  both as above. When kwyckr exits, the launcher stops kyckr and exits with
  kwyckr's exit code. When kyckr cannot get ready the first time, the launcher
  exits with kyckr's report and exit code, and kwyckr never starts. When kyckr
  exits after it was ready once, the launcher restarts it and keeps kwyckr
  running, so pages keep working; kwyckr answers backend calls with 503 while
  kyckr is down. In the combined form the launcher never gives up on kyckr:
  after 5 exits within 60,000 ms it keeps restarting it every 8,000 ms. The
  combined form is for local runs only: it refuses `--production` and
  `NODE_ENV=production`.

## 8. Error codes

| Code | Sent when | `retryable` |
| --- | --- | --- |
| `unsupported_protocol_version` | `hello` has no version in common with the launcher | false |
| `protocol_version_mismatch` | a message after `ready` has another `protocol_version` | false |
| `not_ready` | the product's first line is not `hello` | false |
| `malformed_message` | a line is not JSON or does not match the schema | false |
| `message_too_large` | a line is longer than 65,536 bytes | false |
| `unknown_operation` | `operation` is not `status` | false |
| `invalid_input` | `input` breaks the operation's rules (for `status`: it is not empty) | false |
| `duplicate_request_id` | the `request_id` is already in flight | false |
| `busy` | the product cannot answer now | true |
| `deadline_exceeded` | the answer was not ready within `deadline_ms` | true |
| `shutting_down` | the request came after `shutdown` | true |
| `internal_error` | a side failed in a way it did not expect | false |
| `bad_token` | `hello` has no token, a token of the wrong form, or the wrong token | false |

`message` is plain text for people. Programs MUST decide by `code`, never by
`message`. `details` MAY add facts as a JSON object. A `message` MUST NOT
contain the token.

## 9. Fixtures

`fixtures/` holds test cases for the launcher and the products. Each `*.json`
file there is one conversation:

```json
{
  "description": "what the case shows",
  "messages": [
    { "from": "product", "message": { "...": "one schema.json message" } },
    { "from": "launcher", "message": { "...": "one schema.json message" } }
  ]
}
```

Every `message` in a conversation matches `schema.json`. A side passes a case
when it sends the messages of its own side in that order, after it reads the
messages of the other side. The token in the fixtures is a fixed test value, not
a secret. `fixtures/rejected.json` lists single lines that the named receiver
MUST answer with the given error code, with the reason for each.

## 10. Changes

Changes inside v1 only add things and stay backward compatible (see
`api/README.md`). A breaking change needs a new major version folder (`v2`).
