## #9118 - 2D Contour: helix orbits of two rings in one band keep clear of each other

**What was decided.** `emit_band` and `emit_band_avoid` record each ring's move
span in `ring_spans: Vec<(usize, Range<usize>)>` and pass the slice and ring
index in `Engage` (`push_open_piece` passes `&[]` on `sink.first_entry`, before
any ring emits moves). In `contour_bore_helix::helix_onto`:

- When `BoreStep::opened` is true, `helix_onto` checks `ring_orbit` for the
  exact orbit that this ring landed at `prev_z` (including moves emitted in the
  current level's step-down passes). It reuses that orbit when the disc clears
  `center`, the link to `e2` holds, turns fit, and flat feeds stay within one
  stepdown. The under-radius note uses `r + 1e-3 < p.helix_radius` so lattice
  rounding never emits a false note at the requested radius.
- A lower level that starts below the stock top (`s.opened` or
  `from < stock_ceiling(p) - 1e-6`) never jumps to an unopened replacement site.
  If `ring_orbit` did not reuse an opened column, `helix_onto` keeps `main`'s
  `prior`-clear site.
- On a top or fresh level (`!s.opened && from >= stock_ceiling(p) - 1e-6`),
  `helix_onto` builds `other` from `ring_spans` where `ri != ring`. If `main`'s
  `prior`-clear site does not cross `other` over `[top, bottom_z]`
  (`orbit_crosses_prior`), `helix_onto` emits `main`'s site directly.
- If `main`'s site crosses `other` over `[top, bottom_z]`, `helix_onto` searches
  `a.helix_radii` for a replacement site. A replacement must satisfy all of:
  1. Clear of `prior` and `other` over `[top, bottom_z]` (`orbit_crosses_prior`).
  2. Either closes on `e2`, or has `Lead::None` with a direct `links_to` path
     (so no unproved flat link can cross an unseen `lead_off`).
  3. Simulated in a fresh `PathBuilder::new(b.at())` (without cloning `b`) via
     `helix_with_link_over`, with no `Plunge`, no crossing of `prior` or
     `b.moves()`, no downward rapid into uncut stock, and flat feeds within one
     stepdown (`cand_safe_in_stock`).
  If no replacement passes every check, `helix_onto` falls back to `main`'s
  `prior`-clear site at the first fitting radius.

**Why.** In a multi-ring band (such as a pocket with an island), rings share the
same eroded bore room. Checking only `prior` let a second ring place its helix
where its turns met an earlier ring's helix (`Warning::Crossing`). Checking only
the first level's Z missed circles that overlapped in XY and crossed on a lower
level with a shorter stepdown. Moving on a lower level below the stock top
caused rapids into stock and cuts deeper than one stepdown. Adding an off-seam
link when leads are active could cross the ring's own lead-out.

**Dropped.**

- Moving to a replacement site on a lower level (`s.opened` or
  `from < stock_ceiling(p) - 1e-6`). A lower level starts in an opened column
  and must not rapid or cut into uncut stock at an unopened site.
- Checking `main`'s site only at the current level's Z. Two overlapping circles
  can miss on level 1 and cross on a shallower final level.
- Cloning the full `PathBuilder` per candidate trial. A fresh `PathBuilder`
  starting at `b.at()` simulates only the candidate moves.

**Cost to change later.** Low: two fields on `Engage`, span tracking in
`contour.rs` and `contour_avoid_emit.rs`, `read_slice`/`standing` in
`contour_avoid_stock.rs`, `helix_with_link_over` in `contour_new_column.rs`,
and site selection in `contour_bore_helix.rs`.
