## #9463 - Re-read leaning uncut-stock shank hits against closed 3D solids

**What was decided.** In `verify::acquit_kerf_by_stock_top`, re-read leaning
`Warning::ShankHit { part: false, .. }` findings against the closed 3D stock
and part shells (`lean_stock_top::LeanSolid`). Probe the shank, holder, and
any non-cutting pilot (`Cutter::pilot_band`) via `SolidIndex` across swept
3D chord pieces (including all arc planes), `midpose::intervals` widened by
`iv.swing * reach.hypot(max_r)`, and the 5x5 uncoordinated `(path, turn)`
grid. Keep upright feeds on the existing plan-projection `FacetGrid` path.
Include any wider declared round-bar solid in `stock_top_law::acquit_both`
when re-reading `ShankHit { part: false, .. }`. Add no cache stamp salt.

**Why.** Laws (c), (c4), and (c5) model uncut stock columns as vertical
material up to `VerifyContext::stock_top_z` (the highest point of the stock's
upright box). When a stock is turned to an odd angle (such as 45 degrees
about X in Setup 2), the empty air corners of that box stand as uncut stock
and convict a clear leaning shank or holder. A 2D plan-projection height
bound cannot judge a leaning cylinder in 3D, so `acquit_kerf_by_stock_top`
kept every leaning conviction.

Testing the 3D steel atoms against the closed stock and part shells proves
whether the assembly enters uncut material in 3D. The re-read fails closed
on open or unreadable shells, unknown stock fidelity, non-finite inputs, and
unreadable axes. It also keeps verdicts for rapids, rotary moves, cycle first
moves, standing-down modes, and any real hit at the end pose, mid-turn, or
uncoordinated pose. Because this change only acquits false positives and
never adds a refusal or alters a toolpath, a cache stamp salt is not needed.

**What was considered and dropped.**
- Replacing the height-field rest model in laws (c), (c4), and (c5) with a
  3D solid query during the main scan. Dropped because `SolidIndex` on closed
  stock and part shells already exists, runs lazily only when a leaning
  `ShankHit { part: false, .. }` is raised, and leaves upright paths
  byte-identical.
- Skipping `acquit_kerf_by_stock_top` on any move with `turning[at] == true`.
  Dropped because 5-axis surface normals carry `1e-16` floating-point noise
  between adjacent moves, which marks nearly every move as turning in
  `sweep::turning_moves`. Instead, `LeanSolid` uses `midpose::change`
  (`1e-9` rad) and checks both `midpose::intervals` and the uncoordinated
  turn grid whenever the pose changes.

**Cost to change later.** Low. `LeanSolid` is isolated in
`crates/sim/src/verify/lean_stock_top.rs` behind the existing
`acquit_kerf_by_stock_top` boundary.
