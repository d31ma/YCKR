# Dates in path, query, header and cookie values

A Python route may now read `date`, `datetime` and `time` from `@FromPath`, `@FromQuery`, `@FromHeader` and
`@FromCookie`, also as an optional value. A query may also read a list of them, such as `list[date]`.

- The text must be ISO 8601, as for a field of a model: `2026-12-29`, `18:22:30` or `2026-12-29T18:22:30Z`.
- Wrong text, such as `2026-02-30`, is refused.
- A Python `datetime` or `time` may have a time zone or none. YCKR never guesses a zone.
- A fraction of a second may have up to 9 digits. Python keeps 6 and cuts the rest.
- In a query, write the `+` of a time zone as `%2B`: `?begins=2026-12-29T18:22:30%2B01:00`. A plain `+` means a
  space there, so the value is refused.

## For code that uses YCKR

`TextValue::convert` gives `None` for wrong date text. Before, it accepted every text for a date.
