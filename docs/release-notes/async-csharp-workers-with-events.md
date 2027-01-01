# An async C# or F# worker beside an event listener sends all its events

A C# or F# worker whose service has an `OnEvent` method may return `Task`, `Task<T>`, `ValueTask` or `ValueTask<T>`. The
worker now finishes before its events are sent and closed.

- An event that the worker published after its first wait was lost. Its listeners now get it.
- A worker that returned `ValueTask` or `ValueTask<T>` answered with the state of the task. It now answers with the
  result.
- When the task fails, the events that wait in the queue are not sent. A worker that is not async already worked this
  way.

## For code that uses YCKR

Only the generated code changes. Lower the workers again to get it.
