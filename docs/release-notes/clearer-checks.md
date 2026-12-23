# Clearer checks and fewer false refusals

- A Python class file may import the modules of the standard library, for example `import time` or
  `from datetime import datetime`. A refused import (`YC2101`) names its line and its text. The Python files of one
  entry are joined into one module, so one name must have one meaning: `import datetime` in one file and
  `from datetime import datetime` in another is refused.
- A Python method may write its parameters on several lines, with `) -> Task:` on its own line.
- In Go, a query may take its text from any `const` (`YC1325`). A variable or a parameter with the same name in the
  file is still refused.
- `@RequestRoute("/")` with `@PostRoute("/echo")` is the route `/echo`.
- In JavaScript and TypeScript, a missing optional route value (`hours?: number`, or `[hours]` in JSDoc) arrives as
  `undefined`, so a default value works. A type with only `null` still gets `null`.
- In a test unit, `construct` gives a class only the fakes that it has a field for. A fake for another class is no
  longer an error.
- The build check for a fixed address (`YC1326`) also accepts a host that a profile file lists. The server still
  reads only the profile that it runs with.
- An unknown annotation in a JavaScript or TypeScript test file is refused with its name and its line.
- `YC1333` says by which name a view reads a service. `YC1403` prints the hash of the file.

## For code that uses YCKR

- `DeclaredHosts::server_in_every_profile(project)` is new. `DeclaredHosts::yon(project)` is the same as before.
- `BuildCommit` helps a tool to print its commit. The build script prints each line of
  `BuildCommit::cargo_lines(folder)`, and the tool prints `BuildCommit::version_text(option_env!("PRODUCT_COMMIT"))`.
