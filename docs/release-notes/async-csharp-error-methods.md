# An async C# or F# error method answers with the result of its task

A C# or F# `HandlesError` method that returns `Task`, `Task<T>`, `ValueTask` or `ValueTask<T>` now finishes before the
answer is written.

- A `Task` or `Task<T>` error method answered 500. It now answers with its own status and its result.
- A `ValueTask` or `ValueTask<T>` error method answered with the state of the task in its body. It now answers with the
  result.

## For code that uses YCKR

Only the generated code changes. Lower the controllers again to get it.
