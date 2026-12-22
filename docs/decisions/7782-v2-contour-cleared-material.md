## #7782 - V2 2D Contour cleared material from more earlier passes

**Decided.**

- Each earlier pass carries its conservative cutting profile (`WallTool`:
  `Flat`, `Bull`, `Ball`, or `Cone`) in `WallPass` (`contour_v2_cleared.rs`).
  At contour level `z`, each upright non-rapid move at or below `z` inside the
  picked walls computes its conservative lower-bound height above the raised
  tip, `dz = (z - max(from.z, to.z)).max(0.0)`, and its exact horizontal cut
  radius `r_eff = tool.radius_at(dz)`:
  - `Flat { radius }`: `radius` for `dz >= 0`.
  - `Bull { radius, corner }` (`0 < corner < radius`): `radius` for
    `dz >= corner`, else `(radius - corner) + sqrt(dz * (2 * corner - dz))`.
  - `Ball { radius }`: `radius` for `dz >= radius`, else
    `sqrt(dz * (2 * radius - dz))` (`0` at `dz = 0`).
  - `Cone { radius, cot }`: `min(dz / cot, radius)` (`0` at `dz = 0`).
- Tools without a proved upright column (turning, grooving, threading,
  undercut, waterjet, laser, probe, torch, electrode, wire, center drill, form
  mill, or an invalid bull corner) contribute nothing.
- The physical cleared material at `z` is the union of `Region::sweep_fine`
  (0.5 um arc flattening) of each pass's cuts at its own `r_eff` (quantized
  downward to 0.1 um for non-flat tools so it never over-claims). Eroding the
  union by the contour tool's radius (`offset_fine(-r_c, 0.0005)`) gives the
  contour tool's safe cutter-centre region `swept`.
- When all contributing passes are flat end mills of the contour tool's own
  diameter, `contour_v2` keeps the exact raw centerlines as `cuts`. Otherwise
  `cuts` is built from the closed boundary loops of `swept` and its concentric
  inward offsets (`step = 0.9 * r_c`), so `camcraft_pathkernel::finish`
  verifies the upper leave bound, lower leave bound, `FINISH_SWEPT_NOT_CUT`,
  and interior plunge clearance without weakening any kernel invariant.
- Keep-down links (`contour_v2_links.rs`) store the physical cleared `Region`
  and erode by `r_c`, so stay-down proofs work uniformly after larger,
  non-flat, or earlier-setup passes.
- Cross-setup passes (`crates/app/src/rest/wall_passes.rs`) follow the same
  carry law as `rest::across` (`stock_sim::carry::entry`): the chain extends
  only across `Entry::Carry(turn)` ("What <setup> leaves behind"), stopping at
  `Entry::Clip`, `Entry::NewBlock`, or any refused carry. Only earlier setups
  whose composed transform into the consumer setup preserves `+Z` (`uz = +Z`,
  right-handed XY rotation, no flip, no side-on turn) contribute transformed
  passes.

**Why.**

- Sweeping each pass by its own effective radius at `z` and eroding the union
  by the contour tool's radius is exact Minkowski opening: unreached corners
  of a larger tool, floor fillets of a bullnose or ball nose, and narrow slots
  of a smaller tool are automatically missing from `swept` and refused by
  `camcraft_pathkernel::finish` with `V2_NOT_ROUGHED`.
- Using 0.5 um arc flattening (`sweep_fine` / `offset_fine`) keeps polygon
  sagitta well below the 5 um `FINISH_FIT_TOL` while staying strictly
  inscribed (conservative).
- Restricting cross-setup cuts to carried setups with `+Z -> +Z` ensures an
  earlier cut from a flipped or side-on setup never claims air under an uncut
  roof.

**Dropped.**

- Weakening `camcraft_pathkernel::finish` to accept `cuts` away from `swept`:
  synthesizing boundary and interior rings from `swept` keeps every kernel
  proof intact.
- Reading dexel rest grids for cross-setup or flipped cuts: dexel cells are
  far coarser than the 5 um finish bound (same reason as `#7774`).

**Cost to change later.**

- Low: isolated to `contour_v2_cleared.rs`, `wall_passes.rs`, and
  `Region::sweep_fine`.
