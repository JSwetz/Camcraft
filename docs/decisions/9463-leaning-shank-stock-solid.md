## #9463 - Re-read leaning uncut-stock shank hits against closed 3D solids

**What was decided.** In `verify::acquit_kerf_by_stock_top`, re-read leaning
`Warning::ShankHit { part: false, .. }` findings against the closed 3D stock
and part shells (`lean_stock_top::LeanSolid`). Probe the shank, holder, and
any non-cutting pilot (`Cutter::pilot_band`) via `SolidIndex` across swept
3D chord pieces (including all arc planes). On any move whose pose changes
under either `midpose` or `sweep` modal pose rules, prove the entire 2D
`(path, turn)` rectangle `[0, 1] x [0, 1]` clear via adaptive turn-interval
subdivision with padded continuous chord sweeps (`base_grow + piece_grow +
half_swing * swing_arm`), failing closed at the depth cap or on any doubt.
Keep upright feeds on the existing plan-projection `FacetGrid` path. In
`stock_top_law::acquit_both`, include any wider declared round-bar solid and,
for a carried setup judged as an upright box, also re-read remaining stock
findings against the proved closed carried stock solid(s) (`Carried::solids`
grown by `Carried::error`). Add no cache stamp salt.

**Why.** Laws (c), (c4), and (c5) model uncut stock columns as vertical
material up to `VerifyContext::stock_top_z` (the highest point of the stock's
upright box). When a stock is turned to an odd angle (such as 45 degrees
about X in Setup 2), the empty air corners of that box stand as uncut stock
and convict a clear leaning shank or holder. A 2D plan-projection height
bound cannot judge a leaning cylinder in 3D, so `acquit_kerf_by_stock_top`
kept every leaning conviction.

Testing the 3D steel atoms against the closed stock and part shells proves
whether the assembly enters uncut material in 3D. Because law (c3) skips a
turning move that law (c) already convicted, proving the full `[0, 1] x
[0, 1]` `(path, turn)` rectangle clear with padded swept cells ensures no
uncoordinated mid-turn collision (including at `s = 0` or between discrete
points) is ever acquitted, while proving clear moves in 1-2 queries instead
of a dense grid. The re-read fails closed on open or unreadable shells,
unknown stock fidelity, non-finite inputs, unreadable axes, rotary deltas of
180 degrees or more, turns with an endpoint near the `A = +-90` gimbal pole,
and `VerifyContext::lean_turn_path` (`LeanTurnPath`), failing closed on any
turning move unless the setup's mounted machine is known to turn the
canonical `(A, B)` letters as they are (an A/B table with B on A, or a
lone A table), on any rotary delta >= 180 degrees after `0.001` deg
post-lattice rounding, and on turns with either endpoint near the
`A = +-90` gimbal pole. For non-turning leaning moves (same start/end pose),
the 3D solid check stays independent of machine kinematics. Add no cache
stamp salt.

**What was considered and dropped.**
- Replacing the height-field rest model in laws (c), (c4), and (c5) with a
  3D solid query during the main scan. Dropped because `SolidIndex` on closed
  stock and part shells already exists, runs lazily only when a leaning
  `ShankHit { part: false, .. }` is raised, and leaves upright paths
  byte-identical.
- Checking a discrete 5x5 `(path, turn)` grid on turning moves. Dropped
  after PR #9673 review showed a real collision at `(s = 0, t = 0.5)` slipped
  between grid points; replaced with gap-free adaptive padded turn-interval
  enclosures.
- Assuming canonical `(A, B)` letter interpolation for turning moves without
  machine kinematics. Dropped after PR #9673 pre-check showed trunnions
  (Haas TR210), tilt heads (`tilthead.mch` `AOuter`), unrounded `< 180` deg
  wrap moves (`B90 -> B-89.9996`), and unstated machines turn differently;
  replaced with `VerifyContext::lean_turn_path` (`LeanTurnPath`) and
  `0.001`-deg post-rounded delta checks.

**Cost to change later.** Low. `LeanSolid` is isolated in
`crates/sim/src/verify/lean_stock_top.rs` behind the existing
`acquit_kerf_by_stock_top` boundary.
