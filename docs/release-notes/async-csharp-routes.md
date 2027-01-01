# An async C# or F# route answers with the result of its task

A C# or F# controller method that returns `Task`, `Task<T>`, `ValueTask` or `ValueTask<T>` now finishes before the
answer is written.

- A `Task` or `Task<T>` route answered 500. It now answers like a method that is not async.
- A `ValueTask` or `ValueTask<T>` route answered 200 with the state of the task in its body. It now answers with the
  result.
- An error inside the task now reaches the `HandlesError` method for its type.

## For code that uses YCKR

Only the generated code changes. Lower the controllers again to get it.
