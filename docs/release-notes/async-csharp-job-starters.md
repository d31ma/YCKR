# An async C# or F# scheduled worker may start a job

A scheduled worker with `StartsJob` may now return a task of the job input. YCKR refused it with YC1505 before.

- C#: `Model`, `Model?`, `Task<Model>`, `Task<Model?>`, `ValueTask<Model>` or `ValueTask<Model?>`.
- F#: `Model`, `Model option`, and `Task` or `ValueTask` of each of them.

```csharp
[Schedule({"fixedDelaySeconds":30})]
class Handler
{
    [StartsJob("mirror")]
    public static async ValueTask<Mirror?> POST() { return await NextMirror(); }
}
```

The task finishes first. Its value is the input of the job, and an empty value starts no job. A task without a value, or
a task of another type, is still refused with YC1505. The message now names the forms that C# and F# accept.

For a route with `StartsJob`, see [An async C# or F# route may start a job](async-csharp-job-routes.md).

## For code that uses YCKR

The runtime must wait for `Task<T>` and for `ValueTask<T>` before it writes the answer of a worker. A runtime that waits
only for `Task<T>` starts the job with the state of the `ValueTask`.
