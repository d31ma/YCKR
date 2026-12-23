# `yckr` starts the local builds that the config file names

`engines.kwyckr`, `engines.kyckr` and `engines.byckr` in `~/.yckr/config.json` hold the absolute path of a local build.
`yckr` now starts that file when no version is given:

1. `--<flag>-path <file>` or `--<flag>-version <version>`
2. the version in `yckr.lock`
3. `engines.<engine>` in `~/.yckr/config.json`

A project script such as `yckr --kw bundle` therefore runs a local build without a flag and without `yckr.lock`. Before,
it stopped with exit code 2. A project that pins a version still gets that version.

The start line says `LOCAL build`. A path that is not a file is refused with `YC1801`, and a file that is not executable
with `YC1802`. Both name the setting.
