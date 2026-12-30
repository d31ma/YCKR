# Spaces and Other Letters in Request Paths

A request path and a path variable now accept spaces and letters such as `é`,
in every language.

- A path variable is plain text. `My first é` is sent as `My%20first%20%C3%A9`,
  and `%` is sent as `%25`. Do not encode the value yourself.
- A path variable is refused when it is empty, `.` or `..`, is longer than 256
  bytes, or holds a slash, a backslash or a control character.
- A request path may hold `%` codes. A code that is already there stays as it
  is.
- A request path is refused when a part of it, decoded once, is `.` or `..`, or
  holds a slash, a backslash or a control character. An encoded slash (`%2F`)
  was accepted before and is refused now.
- `yckr_core::safe_path` has the new functions `written_path` and
  `written_value`. They return the text to send, or `None` when it is refused.
