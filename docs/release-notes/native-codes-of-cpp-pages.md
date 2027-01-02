# Native codes of C++ pages

A C++ page answers a wrong native request with a code. The codes no longer hold the name of a tool.

| Before | Now |
| --- | --- |
| `TY_NATIVE_ROUTE` | `NATIVE_ROUTE` |
| `TY_NATIVE_SERVICE` | `NATIVE_SERVICE` |
| `TY_NATIVE_OWNER` | `NATIVE_OWNER` |

The messages did not change. The old codes are gone, with no alias.

## For code that uses YCKR

Code that reads one of these codes must read the new one in the same change that takes this version.
