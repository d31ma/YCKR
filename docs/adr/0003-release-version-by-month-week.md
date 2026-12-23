# ADR 0003: Release versions are `YY.MM.WW.DD` and are ordered by date

- Status: accepted
- Date: 2026-12-21
- Decided by: the maintainer (the form, and the order by date), and the hub (week 06)

## Context

Releases of the YCKR family used UTC CalVer `YY.WW.DD`: ISO year, ISO week and ISO weekday, for example `26.46.02`.
On 2026-12-20 the maintainer chose a new form, `YY.MM.WW.DD`, from the UTC date: two-digit year, two-digit month,
week of the month (weeks start on Monday, week 01 holds the 1st) and ISO weekday (Monday = 01). Sunday 2026-12-20 is
`26.12.03.07`. Package files that take only three numbers without leading zeros (Cargo, npm) use `YY.MM.WWDD`, with
`WWDD = week x 100 + day`: `26.12.307`. Old tags stay as they are. The same-day suffix `-1`, `-2` stays.

Compared as numbers, every new version of 2026 is lower than the old ones (`26.12...` against `26.46...`). So tools
that sort by number would treat a new release as older.

A month whose 1st falls late in the week has a sixth week: 2026-11-30 is `26.11.06.01`.

## Decision

1. The maintainer, 2026-12-21, answering the hub's card: "Order by date (Recommended)". One shared rule turns the old
   form and the new form into a UTC date and compares the dates. A same-day suffix `-N` sorts after the plain version
   of that day, and by N.
2. The hub, 2026-12-21: the week of the month is 01 to 06. A check must also prove that the parts name a real date.
3. YCKR owns the rule in two copies with the same behaviour and the same test dates:
   - Rust: `yckr_contracts::ReleaseVersion` (`parse`, `from_date`, `date`, `sequence`, `four_part`, `three_part`,
     `Ord`, `Display`) and `ReleaseVersionError`.
   - JavaScript: `scripts/release/release-version.mjs` (`ReleaseVersion.parse`, `isValid`, `fromDate`, `compare`,
     `date`, `fourPart`, `threePart`, and a command line: `check`, `four-part`, `three-part`, `from-date`). It imports
     only from Node itself, so other repositories copy it unchanged.
4. `yckr --version` prints the content of `VERSION`. The release workflow refuses an input that is not the four-part
   form, that does not name a real date, or that differs from `VERSION`.
5. The launcher's protocol identity (`LAUNCHER_VERSION` in the control connection) stays the crate version. It is
   not a release version and nothing checks its form.

## Consequences

- Every repository that sorts or checks release versions copies `release-version.mjs` or calls `ReleaseVersion`,
  instead of `sort -V` or a number compare.
- The `VERSION` files change to the new form at release time, not before.
