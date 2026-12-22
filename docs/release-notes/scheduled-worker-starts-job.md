# A scheduled worker starts a job, and a job starts with the server

Two additions to the marker rules. They work in every worker language, C++ included.

## A scheduled worker starts a job

Write `@StartsJob("mirror")` on its own line directly on `POST` of a worker that has a `@Schedule` marker. The value
that `POST` returns is the input of the job. An empty value (`null`, `nil`, `None`) starts no job.

```ts
@Schedule({"fixedDelaySeconds":30})
class Handler {
  @StartsJob("mirror")
  static POST(): Mirror | null { return nextMirror(); }
}
```

In Go the return type is `Mirror`, `*Mirror`, `(Mirror, error)` or `(*Mirror, error)`:

```go
// @Schedule({"fixedDelaySeconds":30})
type Handler struct{}

// @StartsJob("mirror")
func (Handler) POST() (*Mirror, error) { return next, nil }
```

The other languages write "the model or nothing" in their usual way: `Mirror | None` or `Optional[Mirror]` (Python,
marker `@starts_job`), `?Mirror` (PHP), `Mirror?` (Kotlin, C#, Dart), `Mirror option` (F#), `Option<Mirror>`
(Rust), `# @return [Mirror, nil]` (Ruby), `Mirror|nil` (Lua), `std::optional<Mirror>` (C++). In Java and Groovy every
model may be null. In JavaScript write `/** @returns {Mirror | null} */`.

Refused at build time with YC1505:

- the job does not exist, or its `POST` takes no input;
- the return type is not the input of the job, or there is no written return type;
- the marker is not on `POST`, is there twice, shares its line with code, or has a wrong job name;
- the schedule also has `changesOutgoingHosts`. `POST` returns one value, so it cannot be both the list of hosts and a
  job input. Split the work into two workers.

`@StartsJob` in a worker without `@Schedule` is refused with YC2015.

## A job starts with the server

`@Job` accepts two new keys:

- `startwithserver` (`true` or `false`, default `false`): the job starts at every start of the server.
- `restartafterseconds` (1 to 3600, no default): after a failure the job starts again after this wait. Without the key
  there is no restart.

```ts
@Job({"mostseconds":3600,"startwithserver":true,"restartafterseconds":30})
class Handler {
  static POST() { return {}; }
}
```

Refused at build time with YC1504:

- `restartafterseconds` without `"startwithserver":true`;
- `startwithserver` together with `"restart":true`;
- a `POST` that takes an input in a job that starts with the server.

## For code that uses YCKR

- `ScheduledWorker::starts_job()` gives the job name, or `None`.
- `Job` has the new public fields `start_with_server: bool` and `restart_after_seconds: Option<u64>`. Code that builds a
  `Job` value itself must set them.
- The lowered worker source no longer holds the `StartsJob` marker, so no language runtime needs to know it.
