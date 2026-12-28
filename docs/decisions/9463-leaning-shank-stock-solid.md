## #9463 - Re-read leaning uncut-stock shank hits against closed 3D solids

**What was decided.** In `verify::acquit_kerf_by_stock_top`, re-read leaning
`Warning::ShankHit { part: false, .. }` findings against the closed 3D stock
and part shells (`verify::lean_stock_top::LeanSolid`), using `SolidIndex`
across each move's swept pieces, its `midpose::intervals` (widened by
`iv.swing * reach`), and the 5x5 uncoordinated `(path, turn)` grid. Keep
upright feeds on the existing plan-projection `FacetGrid` path. Include any
wider declared round-bar solid in `stock_top_law::acquit_both` when
re-reading `ShankHit { part: false, .. }`. Add no cache stamp salt.

**Why.** Laws (c), (c4) and (c5) model uncut stock columns as vertical
material up to `VerifyContext::stock_top_z` (the highest point of the stock's
upright box). When a stock is turned to an odd angle (for example 45 degrees
about X in Setup 2), the empty air corners of that upright box stand as uncut
stock and convict a clear leaning shank or holder. A 2D plan-projection height
bound cannot judge a leaning cylinder in 3D, so `acquit_kerf_by_stock_top`
previously kept every leaning conviction. Checking the 3D steel atoms (shank,
holder and any pilot band) against the closed stock and part shells proves
whether the assembly enters uncut material in 3D, while failing closed on open
or unreadable shells, unknown stock fidelity, non-finite moves, unreadable
axes, rapids, rotary moves, cycle first moves, standing-down modes, and any
real hit at the end pose, mid-turn, or uncoordinated pose. Because this change
only acquits false positives and never adds a new refusal or changes a
generated toolpath, a cache stamp salt is not needed.

**What was considered and dropped.**
- Replacing the height-field rest model in laws (c)/(c4)/(c5) with a 3D voxel
  or dexel solid query during the main scan. Dropped because `SolidIndex` on
  closed stock and part shells already exists, runs lazily only when a leaning
  `ShankHit { part: false, .. }` is raised, and leaves upright paths
  byte-identical.
- Skipping `acquit_kerf_by_stock_top` on any move with `turning[at] == true`.
  Dropped because 5-axis surface normals carry `1e-16` floating-point noise
  between adjacent moves, which marks nearly every move as turning in
  `sweep::turning_moves`; instead, `LeanSolid` uses `midpose::change`
  (`1e-9` rad) and checks both `midpose::intervals` and the uncoordinated turn
  grid whenever the pose changes.

**Cost to change later.** Low. `LeanSolid` is isolated in
`crates/sim/src/verify/lean_stock_top.rs` behind the existing
`acquit_kerf_by_stock_top` boundary.
