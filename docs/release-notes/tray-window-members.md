# Tray apps: a shared window, a material, a quit grant, no menu and a title width

The tray manifest gains five optional members. Every manifest that was valid before is still valid and works as
before. Each refusal uses `YC1601`, like every other manifest check. The design is in KWYCKR's ADRs 0157 to 0161.

| Member | Values | Default | Refused when |
| --- | --- | --- | --- |
| `tac.application.trayWindow` | a tray window object, the same members as an item `window` | none | no tray item uses it |
| tray item `window` | a tray window object, or the text `"shared"` | none | `"shared"` without `trayWindow`; any other text |
| tray window `material` | `"opaque"` or `"popover"` | `"opaque"` | any other value |
| `tac.nativeCapabilities` | adds `"quit"` (a page or service may quit the app) | not granted | a name twice, as before |
| tray item `menu` | `true` or `false` | `true` | `false` without the `quit` grant, without a window, or with `items` |
| tray item `titleWidth` | a sample text that fixes the item's width | none | blank, over 127 UTF-8 bytes, or control characters |

```json
"tac": {
  "nativeCapabilities": ["quit"],
  "application": {
    "trayWindow": { "page": "/", "width": 600, "height": 930, "material": "popover" },
    "tray": [
      { "id": "cpu", "icon": "/shared/assets/tray-cpu.png", "window": "shared", "menu": false, "titleWidth": "100% 12.0 cores" },
      { "id": "memory", "icon": "/shared/assets/tray-memory.png", "window": "shared", "menu": false }
    ]
  }
}
```

## For code that uses yckr-core

- `NativeApplication` has a new field `tray_window: Option<NativeTrayWindow>`. Code that builds it field by field
  adds `tray_window: None`.
- `NativeTray.window` is now `Option<NativeTrayWindowChoice>` (`Own(window)` or `Shared`). Read an item's own window
  with `own_window()`, or the window it opens (own or shared) with `NativeApplication::window_of(&tray)`.
- `NativeTray` has new fields `menu: bool` and `title_width: Option<String>`.
- `NativeTrayWindow` has a new field `material: NativeTrayMaterial`.
