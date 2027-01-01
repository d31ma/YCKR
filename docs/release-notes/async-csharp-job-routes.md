# An async C# or F# route may start a job

A route with `StartsJob` may now return a task of the job input. YCKR refused it with YC1504 before. C# and F# accept
`Model`, `Task<Model>` and `ValueTask<Model>`.

```csharp
[PostRoute("/run")]
[StartsJob("mirror")]
public async Task<Mirror> PostMirror() { return await NextMirror(); }
```

The task finishes first, and its value is the input of the job. To start no job, throw an error, as in a method that is
not async. The `HandlesError` method for that error then answers.

A route still cannot return "the model or nothing" (`Mirror?`, `Mirror option`), with or without a task. YC1504 now
names the forms that C# and F# accept.

## For code that uses YCKR

Only the check changes. The generated code already waits for the task.
