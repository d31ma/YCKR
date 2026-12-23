# A number that does not fit its field is refused

A number in a request body that does not fit the type of its field is now refused before the handler runs. Before,
several languages changed the number without an error. For example, `-1` for a Rust `u64` arrived as
18446744073709551615, and `300` for a Java `byte` arrived as 44.

- The message names the field and the range: `'body.size' must be a whole number from 0 to 255`.
- The check covers plain and optional fields, lists, nested models and named number types such as `type Small = u8`.
- Go, Rust, C#, F#, Java, Groovy, Kotlin and C++ use the width of the declared type.
- PHP `int`, Dart `int` and Lua `integer` take whole numbers of 64 bits with a sign.
- JavaScript and TypeScript `integer` and `bigint` take whole numbers from -9007199254740991 to 9007199254740991,
  because a larger number loses digits when JavaScript reads it. Use text for a larger number.
- Python `int` and Ruby `Integer` hold every whole number that YCKR reads from JSON, from -2^63 to 2^64-1.
- A number for a 32-bit float must be from -3.4028235e38 to 3.4028235e38.
- C++ now keeps every digit of a whole number of 64 bits, also when it writes an answer.

The same check runs on an answer that YCKR compares with its declared type.

## For code that uses YCKR

- `ModelTable::check` needs no change for a body that is a model.
- For a body that is itself a number or a list of numbers, call `ModelTable::check_limited` with
  `NumberLimit::of(extension, type_text)`. `RouteTypes::written_type` gives the type text, also for JavaScript.
- `WholeNumberRange` is public, so a tool can use the same ranges for path, query, header and cookie values.
- `ModelField` has a new field `limit`.
