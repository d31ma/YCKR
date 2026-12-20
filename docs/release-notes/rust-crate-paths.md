# A Rust dependency may be a folder in the project

In `tac.application.rust`, an entry of `dependencies` or `platformDependencies` may now name a crate folder of the
project instead of a version:

```json
{ "probe": { "path": "crates/probe", "features": ["gpu"], "defaultFeatures": false } }
```

- An entry has either `version` or `path`, never both. `features` and `defaultFeatures` work with both.
- The path starts at the project folder and uses `/` between folders. It has 1 to 256 bytes.
- These paths are refused: an absolute path, a path with `\`, `:`, `"` or a control character, an empty folder name, and
  a folder name that ends with `.` or a space. The last rule covers `.` and `..`, and names that Windows reads as
  another folder.
- YCKR checks only the text of the path. The tool that builds the app checks that the folder exists and stays inside the
  project.
- Manifests without `path` read as before.

## For code that uses YCKR

- `RustDependency` has the new field `path: Option<String>`. When it is set, `version` is empty. `RustDependency::toml`
  then writes `path = "..."`, so the caller sets `path` to the absolute folder before it writes the Cargo manifest.
- `RustCompanionCrate::has_vendored_dependencies` is true when an entry has a version, so the vendor folder is needed.
- `NativeRustProject` has the new field `project_root`, the folder where the paths start.
- Code that builds `RustDependency` or `NativeRustProject` with every field by hand must add the new field.
