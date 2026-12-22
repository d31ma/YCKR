# A route can clear the finished runs of a job

A route method marked `@ClearsJobs("mirror")` removes finished runs of the job `server/workers/mirror.*` from the job
list. In Python write `clears_jobs`, in C++ `[[ClearsJobs("mirror")]]`.

```ts
@DeleteRoute("/runs")
@ClearsJobs("mirror")
deleteRuns(): void {}
```

- The marker belongs on a `@PostRoute`, `@PutRoute`, `@PatchRoute` or `@DeleteRoute` method.
- The method may return nothing or any value. The return type has no rule.
- A method has at most one of `@StartsJob`, `@StopsJob` and `@ClearsJobs`.
- The name must be a declared job (`YC1504`).

## For code that uses YCKR

- `Route.clears_jobs` holds the job name, or `None`. YCKR only reads the marker. The server tool decides who may call
  the route and which runs it removes.
