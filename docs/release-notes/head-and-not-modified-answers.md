# HEAD, 204 and 304 answers carry only true headers

The headers of an answer without a body now follow HTTP (RFC 9110).

- A 204 answer to `HEAD` has no `Content-Length`, also when the handler declares one. A 204 answer to `GET` had none before.
- A `HEAD` answer with an empty body and no declared `Content-Length` no longer says `Content-Length: 0`. The length is
  not known, so the header is left out.
- A `HEAD` answer whose body cannot be read is a 500 answer. It now has the length of that 500 answer, as `GET` has, and
  not the length that the handler declared.
- A 304 answer no longer gets the default `Content-Type: application/json; charset=utf-8`. A type that the handler sets
  stays.

A `Content-Length` that the handler declares for `HEAD`, and the length of a body that it writes, are sent as before.

## For code that uses YCKR

`ServerResponse::from_handler` and `ServerResponse::from_head_handler` follow these rules. Their signatures are unchanged.

To upgrade:

- A `HEAD` handler that wants a `Content-Length: 0` must declare it.
- A 304 handler that wants a `Content-Type` must set it.
- The body of `from_head_handler` may have no known size when it is empty. Do not read the size of the body; send it, or
  use only the head.
