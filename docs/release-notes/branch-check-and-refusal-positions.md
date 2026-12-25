# The branch check reads Lua and Groovy, and a refusal names its line

## The branch check

YC1314 refuses a decision or a loop in a public method, and a second one in a private method. It now also reads Lua and
Groovy files.

In Lua, these are public functions: `function ItemService:load(items)`, `function ItemService.load(items)`,
`function load(items)` and `ItemService.load = function(items)`. A function is private when it is `local` or when its
name starts with `_`.

A short check that only returns an error is not a decision:

```lua
local note, err = self.store:read(id)
if not note then
  return nil, err
end
```

In Ruby, a method that `private_class_method` hides now counts as private. It may hold one decision.

C++ files are not read by this check.

## The position of a refusal

A refusal names the line and the column, both counted from 1. The column counts characters:

```text
  --> client/services/ItemService.lua:8:16
```

A refusal of a whole file names only the file.

## The settings of the page and of frames

The services of an application no longer get `html` and `frames` from the client settings.

## For code that uses YCKR

- `Failure::located(root)` reads the refused files below `root` and finds the lines. Call it before you print a failure.
  Project discovery already does this.
- A failure that is not located still prints the byte range.
- `Failure::report()` keeps `start` and `end` in bytes.
- `TacMember::FRAMEWORK_MEMBERS` holds `html` and `frames`.
