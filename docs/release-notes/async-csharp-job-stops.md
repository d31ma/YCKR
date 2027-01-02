# An async C# or F# route may stop a job

A route with `StopsJob` may now return a task of the job id. YCKR refused it with YC2015 before. C# and F# accept text,
`Task<string>` and `ValueTask<string>`.

```csharp
[PostRoute("/stop")]
[StopsJob("mirror")]
public async Task<string> PostStop() { return await RunningMirror(); }
```

The task finishes first, and its value is the id of the job to stop. To stop no job, throw an error, as in a method that
is not async.

A task without a value, or a task of another type, is still refused.

## For code that uses YCKR

Only the check changes. The generated code already waits for the task.
