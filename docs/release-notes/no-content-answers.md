# A 204 answer carries no content

An answer with status 204 (No Content) from a handler no longer gets the default
`Content-Type: application/json; charset=utf-8`.

- A 204 answer has no `Content-Type`, also when the handler sets one.
- A 204 answer has no body, also when the handler writes one.
- The other headers of the handler stay.
- Every other status is unchanged.

## For code that uses YCKR

`ServerResponse::from_handler` and `ServerResponse::from_head_handler` follow this rule. Code that removes the
`Content-Type` of a 204 answer afterwards is no longer needed.
