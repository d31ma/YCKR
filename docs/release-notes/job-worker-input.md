# A job worker's POST takes the job input

A worker in `server/workers` marked `@Job` gets its input from the route that starts it. The route marked
`@StartsJob("mirror")` returns a model, and that model is the input of the job worker `server/workers/mirror.*`.

The rule is the same in every language:

- POST takes at most one model, the job input.
- Where the language passes the request to POST, `request` comes first and the job input comes after it.
- Where the language passes no request, the job input is the only parameter.
- A job worker whose POST takes no input is allowed. No route may start it with a model.

In Python, POST takes `request` first:

```python
@job({"mostseconds": 600})
class Handler:
    @staticmethod
    def POST(request, mirror: Mirror):
        return {'status': 204, 'headers': {}, 'body': ''}
```

In TypeScript, POST takes no request, so the job input is the only parameter:

```ts
@Job({"mostseconds": 600})
class Handler {
  static POST(mirror: Mirror) { return {}; }
}
```

The route that starts the job returns the same type:

```ts
@PostRoute("/run")
@StartsJob("mirror")
postMirror(): Mirror { return mirror; }
```

The type is read from the code: after `:` (Python, TypeScript, Rust, Kotlin, Swift, F#), before the name (Java, C#, Dart,
C++), after the name (Go), or before `$name` (PHP). In JavaScript write `/** @param {Mirror} mirror */` and in Lua
`---@param mirror Mirror`.

These are refused at build time with YCKR1504:

- two or more models in a job worker's POST;
- a parameter before `request`;
- a request parameter with another name than `request`, for example `POST(HttpExchange exchange)`, also when its type
  is written with its module, for example `def POST(incoming: urllib.request.Request)`;
- a job input without a written type;
- a POST input in a worker without `@Job` (a scheduled worker's POST still takes no parameters, also in C++ and in a
  worker that declares `Needs`). A request with another name counts as such an input, so
  `def POST(incoming: urllib.request.Request)` is refused here too, the same as `def POST(incoming: Request)`;
- a route with `@StartsJob` that returns another type than the job's input, or that starts a job whose POST takes no
  input.

## For code that uses YCKR

- `DeclaredJob::input()` gives the type text of the job input, or `None`.
- `JobInput::declared(relative, source)` reads it from one worker file.
- A C++ job worker's POST route has its one input in `Route.parameters` (source `Body`).
- At run time the job runner calls POST with the raw request (where the language takes `request`) and, as the job
  input, the value the starting route returned.
