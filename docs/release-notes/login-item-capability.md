# The manifest accepts `loginItem`

`tac.nativeCapabilities` accepts `loginItem` next to `filePicker`. Each name may appear once, in any order. Other names
are refused with `YC1601`, as before.

This change only reads the grant. YCKR does not add a `LoginItem` type to its lists of injected types: the tool that
builds the app provides it.

Code that uses YCKR must look for the grant that it needs by name. A list that is not empty no longer means
`filePicker`.
