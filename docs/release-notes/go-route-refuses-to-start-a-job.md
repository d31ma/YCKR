# A Go route may refuse to start a job

A Go method marked `@StartsJob("copy")` may return `(Copy, error)` as well as `Copy`. When the error is not `nil`, the
route answers through its `@HandlesError` method and no job starts. So the route can refuse first, for example because a
name is taken.

```go
// @PostRoute("/copies")
// @StartsJob("copy")
func (controller *CopiesController) PostCopy(
// @FromBody
 copy Copy) (Copy, error) {
	if controller.names.Taken(copy.Name) {
		return Copy{}, NameTaken{}
	}
	return copy, nil
}
```

- The model must still be the type that the job's `POST` takes. `(Order, error)`, `(Copy, string)` and three values are
  refused with `YC1504`. The help text names the allowed Go forms.
- A route returns a model, not a pointer: `*Copy` and `(*Copy, error)` stay refused on a route. A scheduled worker may
  return them, because it may have nothing to start.
- A scheduled worker already accepted `(Copy, error)`. Its `YC1505` help text now names the Go forms too.
- The rules of the other languages are the same as before.

## For code that uses YCKR

- `Route::returns` keeps the full written type, for example `(Copy, error)`. `Route::starts_job` is the job name, as before.
- `OptionalType::without_go_error("go", &route.returns)` gives the model without the error.
