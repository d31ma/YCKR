# ADR 0004: Page files are named `view.<ext>`, in three steps

- Status: accepted
- Date: 2026-12-21
- Decided by: the maintainer (2026-12-13: the name `view.*`, the words Client and Server, no aliases at the end), and
  the hub (all companion files change, the three steps)

## Context

Page and component files were named after an old code name: `tac.html`, `tac.css`, `tac.js`, `tac.ts`, `tac.rs`,
`tac.swift`, `tac.kt` and `tac.cs`. YCKR decides these names; KWYCKR and KYCKR pin YCKR by rev and hold hundreds of
such files. A rename in one commit would break every tool that moves its pin before it renames its own files.

## Decision

1. Every `tac.<ext>` page or component file becomes `view.<ext>`. The kind of a file depends only on its extension.
2. Step Y1 (YCKR): both names work, with no warning and no difference in behaviour. A folder that holds the same file
   under both names (for example `tac.html` and `view.html`) is refused with YC1309, which names both files and says
   to keep the `view.` one. Help texts that tell the user which file to create name `view.<ext>`, and say Client and
   Server instead of the old code names. Diagnostic codes do not change.
3. Steps K1 to K4 (KWYCKR): move the pin to Y1, then rename its own files, website, scripts and the migrate tool. A
   migrate tool may name `tac.<ext>` as its input: that is the migration, not an alias.
4. Step Y2 (YCKR): the old name is cut. A `tac.<ext>` file is refused with an error that names its `view.<ext>` name.
   No alias stays.

## Consequences

- `yckr_core::page_file_name::PageFileName` is the one place that knows both stems, and Y2 removes `tac` there.
- Realm names such as the `tac` key in `client/manifest.json` are not file names and are not part of this change.
