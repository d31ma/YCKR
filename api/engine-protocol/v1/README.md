# Engine Protocol v1

Status: draft spec (2026-11-28). No product uses it yet. KWYCKR, KYCKR and BYCKR
read it before they build a host or an engine.

This protocol connects a **host** (a product program: KWYCKR, KYCKR or BYCKR) to
a YCKR **engine** that runs as a separate helper process. The host starts the
engine, sends it requests, and reads its answers. `schema.json` defines every
message. This file defines the rules that a schema cannot check: order, time
limits and process behavior.

The key words MUST, MUST NOT, SHOULD and MAY mean what RFC 2119 says.

## 1. Transport

- The host starts the engine program and talks to it through the engine's
  standard input (host to engine) and standard output (engine to host).
- Each message is one JSON object, encoded in UTF-8, on one line, ended by
  `\n` (JSON Lines). A message MUST NOT contain a raw line break.
- Standard error is for human-readable logs only. The host MUST NOT read
  messages from it. The engine MUST NOT write messages to it.
- One line is at most `limits.max_message_bytes` bytes (from `ready`), not
  counting the `\n`. Before `ready`, the limit is 65,536 bytes.
- Every message has `protocol_version` and `kind`. Unknown fields are not
  allowed (`additionalProperties: false`).

## 2. Start and version check

1. The host sends `hello` as its first message. `supported_versions` lists
   every major protocol version the host can speak.
2. The engine picks the highest version that it and the host both support.
   - If there is one, the engine answers `ready` with that version in
     `protocol_version`, its own name and version, the list of operations it
     offers, and its limits.
   - If there is none, the engine answers `error` with code
     `unsupported_protocol_version`, `request_id` null, and
     `details.supported_versions` set to its own list. It then exits with code 2.
3. The host checks `ready`. If `protocol_version` is not in its own list, the
   host stops the engine (section 6) and reports "engine speaks protocol N;
   this host speaks M". The host never falls back to another engine.
4. After `ready`, every message on both sides MUST carry the agreed
   `protocol_version`. A message with another version is answered with
   `protocol_version_mismatch` and is otherwise ignored. The engine checks
   `protocol_version` first, before the rest of the schema, so such a line
   gets this code and not `malformed_message`.
5. A `request` before `hello` gets `not_ready`.

`hello` and `ready` keep the same shape in every future major version, so that
two programs of different versions can always find out that they do not match.
In `hello`, `protocol_version` is always 1: it names the shape of `hello`
itself, and `supported_versions` carries the versions the host can speak.

## 3. Requests and answers

- The host sends `request` with a `request_id` that is unique among the
  requests in flight, an `operation` from the engine's `operations` list,
  a `deadline_ms`, and an `input` object.
- Each operation defines its own `input` and `output` shape in its own spec.
  This protocol only requires them to be JSON objects.
- The engine sends **exactly one** final message for each request: either a
  `response` with the same `request_id`, or an `error` with the same
  `request_id`. Nothing follows the final message for that id.
- Answers MAY come in any order. The host matches them by `request_id`.
- At most `limits.max_in_flight` requests are in flight. One more gets `busy`
  (retryable).
- A `request_id` that is already in flight gets `duplicate_request_id`. The
  first request with that id goes on.
- A line that is not JSON, or does not match `schema.json`, gets
  `malformed_message`. If the engine cannot read a `request_id` from it,
  `request_id` is null.

## 4. Error codes

| Code | Sent when | `retryable` |
| --- | --- | --- |
| `unsupported_protocol_version` | `hello` has no version in common with the engine | false |
| `protocol_version_mismatch` | a message after `ready` has another `protocol_version` | false |
| `not_ready` | a `request` came before `hello` | false |
| `malformed_message` | a line is not JSON or does not match the schema | false |
| `message_too_large` | a line is longer than the limit | false |
| `unknown_operation` | `operation` is not in the engine's `operations` list | false |
| `invalid_input` | `input` breaks the operation's own rules | false |
| `duplicate_request_id` | the `request_id` is already in flight | false |
| `busy` | `max_in_flight` requests are already running | true |
| `deadline_exceeded` | the work did not finish within `deadline_ms` | true |
| `cancelled` | the host sent `cancel` for this request | false |
| `shutting_down` | the request came after `shutdown`, or did not finish within the grace time | true |
| `internal_error` | the engine failed in a way it did not expect (for example a caught panic) | false |

`message` is plain text for people. Programs MUST decide by `code`, never by
`message`. `details` MAY add facts as a JSON object.

## 5. Time limits

All times are in milliseconds and measured by the side that applies them.

| Rule | Limit | What happens |
| --- | --- | --- |
| Start: from the host's `hello` to the engine's `ready` | 10,000 | The host stops the engine (section 6) and reports "engine did not start in 10 s". |
| Request: from the moment the engine reads the request line | `deadline_ms` (1 to 300,000) | The engine stops the work and sends `deadline_exceeded`. |
| Host wait for a final message | `deadline_ms` + 1,000 | The host sends `cancel`, treats the request as `deadline_exceeded`, and MAY restart the engine. |
| Cancel: from the moment the engine reads `cancel` | 1,000 | The engine sends `cancelled` for that request. A `cancel` for an id that is not in flight is ignored. |
| Shutdown: from the moment the engine reads `shutdown` | `grace_ms` (0 to 60,000; hosts SHOULD send 10,000) | The engine takes no new requests (`shutting_down`), lets requests in flight finish, sends `shutting_down` for the ones that do not finish in time, and exits with code 0. |
| Host wait after `shutdown` | `grace_ms` + 1,000 | The host kills the engine. |
| Standard input closes (end of file) | 1,000 | The engine ends all work and exits with code 0. It sends nothing more. |

## 6. Process rules

- The host stops an engine by sending `shutdown`, then closing its standard
  input, then killing it after the waits in section 5.
- When the host ends for any reason, the engine's standard input closes, so
  the engine ends within 1,000 ms (section 5). An engine MUST NOT keep running
  without its host.
- Engine exit codes: 0 after `shutdown` or end of input; 2 when the version
  check fails; 1 for every other failure.
- If the engine exits while requests are in flight, the host treats each of
  them as `internal_error` and MAY start a new engine.

## 7. Fixtures

`fixtures/` holds test cases for hosts and engines. Each `*.json` file there is
one conversation:

```json
{
  "description": "what the case shows",
  "messages": [
    { "from": "host", "message": { "...": "one schema.json message" } },
    { "from": "engine", "message": { "...": "one schema.json message" } }
  ]
}
```

Every `message` in a conversation matches `schema.json`. A host or an engine
passes a case when it sends the messages of its own side in that order, after
it reads the messages of the other side. `fixtures/rejected.json` lists single
lines that an engine MUST answer with the given error code, with the reason
for each.

## 8. Changes

Changes inside v1 only add things and stay backward compatible (see
`api/README.md`). A breaking change needs a new major version folder (`v2`),
and engines SHOULD offer the old version for one release.
