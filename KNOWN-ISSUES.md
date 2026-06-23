# Known issues

## `vertices()` emits degenerate `(0,0)` placeholder vertices for some cells

**Symptom:** a small fraction of cells return one or more vertices at exactly
`lat=0, lon=0` (Null Island) instead of their true corner. On a map this drew spurious
lines/edges converging on Null Island.

**Scope (measured):** ~0.2–1% of cells, concentrated near base cells `06x` and `11x`.
- res 1: 1/72 (e.g. `064`)
- res 2: 6/492 (e.g. `0604`, `0641`, `0645`, `1102`, `1124`, `1126`)
- res 3: 13/3432
- res 4: 48/24012

These cells return e.g. `[v0, v1, v2, (0,0), (0,0), (0,0)]` — real corners followed by
`(0,0)` padding.

**Why the golden suite missed it:** `tests/conformance.rs` `vertices` checks only the
vertex **count** (6/5), not the coordinates, so degenerate `(0,0)` entries pass.

**Affects:** both `igeo7` (Rust) and the canonical `igeo7-py` — same clean-room vertex
algorithm. This is an engine correctness bug, not a renderer bug.

**Current mitigation (renderer-level):** `demo/dggs.js` `cellRing()` drops any `(0,0)`
or non-finite vertex before building a cell ring. A true cell corner never lands exactly
on Null Island, so the filter is safe; affected cells render from their remaining valid
corners (slightly wrong shape) instead of spraying lines to `(0,0)`.

**Proper fix (TODO, in the lib):**
1. Investigate the vertex computation for these cells (likely an ISEA face-boundary /
   singularity edge case in the 5×6 → corner derivation).
2. Strengthen the golden `vertices` test to validate coordinates (finite, in range, and
   matching reference), not just the count — then port the fix to `igeo7-py` too.
