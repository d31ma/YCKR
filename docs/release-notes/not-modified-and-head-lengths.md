# A 304 answer has no length, and a HEAD answer has the length of its body

These answers now follow HTTP (RFC 9110, sections 8.6 and 15.4.5).

- A 304 answer has no body, also when the handler or the middleware writes one.
- A 304 answer has no `Content-Length`, also when a `HEAD` handler declares one. HTTP allows a length there only when it
  is the length of the 200 answer. YCKR does not see the 200 answer, so it cannot check the number.
- A `HEAD` answer whose handler writes a body has the length of that body, as `GET` has. A different `Content-Length`
  that the handler declares is not sent.

A `HEAD` handler that writes no body still sends the `Content-Length` that it declares. The other headers of a 304 answer
stay.

## For code that uses YCKR

`ServerResponse::from_handler`, `ServerResponse::from_head_handler` and `ServerResponse::from_middleware` follow these
rules. Their signatures are unchanged.

To upgrade:

- A `HEAD` handler that wants to declare a length must write no body.
- A client must not read a `Content-Length` from a 304 answer.
