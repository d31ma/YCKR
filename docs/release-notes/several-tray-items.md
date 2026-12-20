# Several Tray Items

`tac.application.tray` accepts one item, as before, or a list of 1 to 16 items.

- Every item in a list needs its own `id`: 1 to 64 ASCII letters, digits, `.`,
  `_` or `-`. A missing id and an id that is used twice are refused with code
  1601. One item outside a list may have an `id` and does not need it.
- The menus of all items together hold at most 32 entries, and an entry id is
  used only once.
- `NativeApplication::tray` is now `NativeApplication::trays`, a list in the
  order of the manifest. It is empty when the manifest declares no tray.
- `NativeTray` has the new field `id`.
- These changes break Rust code that reads `NativeApplication::tray` or builds
  `NativeApplication` or `NativeTray` values. Update it together with the YCKR
  revision it uses. Manifests with one item need no change.
