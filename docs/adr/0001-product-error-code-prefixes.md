# ADR 0001: Each product has its own error-code prefix

- Status: accepted
- Date: 2026-12-02
- Decided by: the maintainer (owner of the products), through the hub

## Context

Every error code used to start with `TY` (from the old TACHYON product), for example `TY1302`. TACHYON is now split
into several products: KWYCKR (frontend), KYCKR (backend), YCKR (shared crates and the `yckr` engine CLI) and BYCKR
(storage). With one `TY` prefix, a user cannot see which product reported an error. 27 numbers are reported by more
than one product today.

`DiagnosticCode` in `yckr-diagnostics` had one fixed prefix, and three public contracts (diagnostics,
handler-protocol and hot-update) only accepted `^TY[0-9]{4}$`.

## Decision

1. Every code has a product prefix:

   | Prefix | Product | Holds |
   |---|---|---|
   | `KW` | KWYCKR | Tac, the frontend |
   | `KY` | KYCKR | Yon, the backend |
   | `YC` | YCKR | the shared crates and the `yckr` engine CLI |
   | `BY` | BYCKR | storage (FYLO before) |

2. The crate that holds the code decides the prefix. A code in a YCKR crate is `YC`, even when it runs inside
   another product (for example the C++ Yon stream runtime in `yckr-source`). The one exception is
   `HandlerProtocolError::CHECK_REJECTED`: it is defined in `yckr-contracts`, but only KYCKR's handler reports it,
   so it is `KY2205`.
3. The number stays. A number that two products report keeps its number, with each product's prefix
   (`KW1302`, `KY1302`, `YC1302`).
4. The 8 codes of the shared engine CLI are `YC` (the same codes `yckr-engine-cli` reports).
5. `DiagnosticCode` carries its product. There is no code without a product: `Product::code(number)` builds one,
   and text parses only with one of the four prefixes.
6. `TY` codes get no aliases. A `TY` code does not parse, and the v2 contracts reject it.
7. The diagnostics, handler-protocol and hot-update contracts get major version 2. Their only changes are the
   code pattern `^(KW|KY|YC|BY)[0-9]{4}$` and the version number 2. Version 1 stays in `api/` for the old
   products. There is no deprecation window: new products speak v2 only.
8. ADRs and released changelog entries keep `TY` as written. The website and current docs use the new prefixes.

## Consequences

- This decision stands in place of the RFC that `api/README.md` asks for before a new major version. The migration
  note is `docs/release-notes/error-code-prefixes.md`. The compatibility fixtures are in
  `api/<contract>/v2/fixtures/`, and one of them proves that a `TY` code fails each v2 contract.
- Handler-protocol v2 changes the wire: every handler frame says `"protocol_version": 2`. KWYCKR and KYCKR must
  move to this YCKR version in the same step, with their own prefixes.
- Every caller of `yckr_core::failure::diagnostic` passes a whole `DiagnosticCode`, so each call names its product.
