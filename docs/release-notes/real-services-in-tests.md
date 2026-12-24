# Real services in tests, and four corrected checks

- In a test, `construct(Type)` builds the real services that the type needs, and the services that those need. A
  `@Fake` with the name of the field still wins. One call builds each service once and shares it. Two calls share
  nothing. Services that need each other in a circle are refused, and the message names the circle. This works in
  JavaScript, TypeScript, Java, Groovy, Kotlin, Dart, C#, F#, Swift, Rust, Go and Ruby. Lua in the browser realm
  does not have it yet.
- A Python `@identity_provider` or `@error_handler` class gets its dependencies from its fields, such as
  `session_service: Annotated[SessionService, needs]`. It needs no extra `@needs(...)` on the class.
- A settings key that is not valid (`YC2010`) is named with its path, for example `jokes.categoriesAddress`. Its value
  is not printed.
- The same problem in one file is printed once, also when several controllers use the file.
- The check for repeated code (`YC1315`) compares the values in a table of plain values, such as a file of translated
  words. Two languages with the same shape are no longer duplicates. A copied table still is.
- A Python name that a model file only passes on, such as `datetime` in `from models import datetime`, has the meaning
  of its first import (`YC2101`). It no longer clashes with `from datetime import datetime`. A model class still
  clashes with a library name, such as a model `Counter` and `from collections import Counter`.
- A signed-in route without a usable identity provider (`YC1323`): when the `@IdentityProvider` class exists but has an
  error, the message names its file. It no longer says that the project has no such class.
