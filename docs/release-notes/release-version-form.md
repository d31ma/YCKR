# Migration note: release version form `YY.MM.WW.DD` (YCKR, 2026-12-21)

Decision record: `docs/adr/0003-release-version-by-month-week.md`.

## What changes

- New releases use `YY.MM.WW.DD` from the UTC date, for example `26.12.03.07` (Sunday 2026-12-20). Tags are
  `v<version>`. Package files use `YY.MM.WWDD`, for example `26.12.307`.
- `yckr --version` prints the release version from `VERSION`, not the crate version.
- Versions are ordered by date. `26.46.02` (2026-11-10) is older than `26.12.03.07`. `26.12.03.07-1` is newer than
  `26.12.03.07`.

## What other repositories do

Copy `scripts/release/release-version.mjs` unchanged, or use `yckr_contracts::ReleaseVersion` in Rust. Check a
version with `node release-version.mjs check <version>`. Get today's version with
`node release-version.mjs from-date "$(date -u +%F)"`.
