# The manifest accepts `loginItem`

`tac.nativeCapabilities` accepts `loginItem` next to `filePicker`. Each name may appear once, in any order. Other names
are refused with `YC1601`, as before.

`LoginItem` is an injected type, like `FilePicker` and `WindowControls`, and `loginItem` is its JavaScript and TypeScript
name. YCKR only knows the names: the tool that builds the app provides the type.

Code that uses YCKR must look for the grant that it needs by name. A list that is not empty no longer means
`filePicker`.
