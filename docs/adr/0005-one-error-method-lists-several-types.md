# ADR 0005: One `@HandlesError` method may list several error types

- Status: accepted
- Date: 2026-12-21
- Decided by: the hub (one method may list several types; handler methods are not exempt from the duplicate-code
  check; the single-type form stays valid)

## Context

An `@ErrorHandler` class needed one `@HandlesError` method per error type. The methods of a large class all have the
same shape, so eight or more error types always tripped the duplicate-code rule YC1315.

## Decision

1. `@HandlesError` may take a list of error type names: `@HandlesError(OrderNotFound, OrderConflict)`. The method then
   declares the root error type of its language on the first parameter (Go `error`, TypeScript `Error`, Python
   `Exception`, and so on). A list that comes with a specific parameter type is refused with YC2015.
2. The old form, `@HandlesError` alone with the type on the first parameter, does not change.
3. Each listed type becomes its own `ErrorMethod` in the plan, all pointing to the same method. Run-time dispatch and
   the most specific match rule do not change.
4. A type named twice in one `@ErrorHandler` class (twice in one list, or in two methods) is refused with the new code
   YC2016. The same type in two classes keeps the project rule (YC2015).
5. Handler methods are not exempt from YC1315.

## Consequences

- C++ (its own parser) and Lua (no root error type entry yet) do not accept the list form yet; each has a ticket.
- KYCKR may map YC2016 to KY2016 (ADR 0001): the number is free in both products.
