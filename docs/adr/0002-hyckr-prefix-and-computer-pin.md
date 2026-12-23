# ADR 0002: HYCKR has the prefix `HY`, and its version belongs to the computer

- Status: accepted
- Date: 2026-12-19
- Decided by: the maintainer (the name HYCKR and the flag `--h`), and the HYCKR plan (the rest)

## Context

HYCKR is a new tool of the YCKR family. Its program is `hyckr`, and the launcher starts it with `yckr --h`.
ADR 0001 gives every product its own error-code prefix, so HYCKR needs one.

HYCKR serves one person on one computer. It must start in every folder. The other tools serve a project, and their
version comes from the `yckr.lock` of that project. Launchers that do not know `h` refuse a `yckr.lock` with that key.
So one `h` line in a shared project file would stop every teammate who has an older launcher.

HYCKR also starts other programs and passes arguments to them, for example `yckr --h run claude -- --quiet`. Before this
change, the launcher read its own flags from every position, also after `--`.

## Decision

1. The prefix of HYCKR is `HY`. `yckr-diagnostics` has the product `Hyckr`, and a code such as `HY0001` parses.
2. The public contracts stay as they are. The code pattern in diagnostics, handler-protocol and hot-update v2 still
   lists `KW`, `KY`, `YC` and `BY` only. HYCKR does not use these contracts. If it ever does, the contract needs a new
   major version first.
3. The version of HYCKR comes from `--h-version`, or from `~/.yckr/yckr.lock` (on Windows
   `%USERPROFILE%\.yckr\yckr.lock`). The format is the same as in a project, with the checksum section:

   ```toml
   format = "1"
   [engines]
   h = "<version>"
   ```

   This file accepts only `h`. The launcher does not read the project's `yckr.lock` for `--h`, so a project file can
   never change or stop HYCKR.
4. `h` and `[sha256.h]` in a project's `yckr.lock` are refused when the launcher reads that file for another tool. The
   message names `~/.yckr/yckr.lock`.
5. The version is not in `~/.yckr/config.json`, because older YCKR programs refuse a key there that they do not know.
6. The launcher reads no argument after the first `--`, for every tool. These arguments, and the `--` itself, reach the
   program unchanged.

## Consequences

- `yckr --kw <command> -- --quiet` now gives `--quiet` to the program. Before, the launcher removed it.
- A product flag after `--` does not choose a tool any more. `yckr --h run claude -- --k` starts HYCKR.
- Code that lists every `Product` must handle `Hyckr`. A code with `HY` does not match the v2 contract pattern.
- The combined form (`yckr --kw --k`) and `yckr doctor` work as before.
