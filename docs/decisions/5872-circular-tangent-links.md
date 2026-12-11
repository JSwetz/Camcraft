## #5872 - Tangent circular links between flat Circular rings and from helix entries

**What was decided:** In flat `Circular` (`crates/motion/src/machining2d/circular_flat.rs`),
alternate emitted ring seam phases between the `+X` and `-X` rays (with exact
cardinal `y = center.y` endpoints in `ring_loop`) and link each consecutive pair
of rings by a planar half-circle arc of center `(at + e) / 2`, radius
`(r1 + r2) / 2`, and the ring's cut sense (`climb`). Validate each candidate
half-circle arc under the existing `ring_links` laws (`within_stay_down` over
arc length `pi * r_arc`, `MIN_ARC_CHORD` fallback, analytic cutter-center disk
and fixture checks, no crossing of earlier level links, and the cleared-column
`SWATH` proof so `stepover > 0.9 * r_tool` still lifts and names `UNCUT_STOCK`).

For flat `Circular` helix entries (`Entry3D::Helix` and `links.transition == Some(Helix)`),
plan the helix analytically inside the cutter-center disk `(center, rc)` with
margin `r + 1e-3 <= rc` (preserving the stand-down to a ring ramp when
`r == rc`):
- Same sense (`helix_ccw == ring_ccw`): place the helix center at `e - r * u`
  so the helix closes directly on the ring start `e` with zero corner and no
  link move whenever `max(rho, 2*r - rho) <= rc`; otherwise, when the helix
  stays within the next ring, place a concentric helix at `center` ending at
  `center - r * u` and join it to `e` by a tangent half-circle arc.
- Opposite sense (`helix_ccw != ring_ccw`): place an externally tangent helix
  at `e + r * u` closing directly on `e` whenever `rho + 2*r <= rc`; otherwise,
  place the helix internally tangent at `p_h = center + r_in * u` inside the
  safe ring band and join `p_h` to `e` by a `ring_ccw` S-turn half-circle arc
  tangent to both the helix and the ring.

In `crates/sim/src/verify/crossing_arcs.rs` (wired from `crossing.rs` for both
`crossed_pairs` and `crossed_pairs_all`), add `planar_feed_runs` and
`planar_circles_non_crossing` with lattice tolerance `3e-6` mm (`3 nm`, three
lattice quanta) so internally/externally tangent or disjoint constant-radius
planar XY circular arcs in the same continuous planar feed run are not falsely
convicted by secant-chord sagitta at tight stepovers. Separate rapid-lifted
passes, circles that are coincident within `chord_tol`, non-finite inputs,
spirals, helices, and genuine overlaps (`>= 4 nm`) remain judged by the chord
predicate.

Update the seven flat `kernel_circular_*.cl` baselines (vault baselines stay
unchanged), the `disc Outside` reading in `laws_holes.rs` (`over 4 -> 2`,
`full 3 -> 2`), `circular_arcs::each_ring_level_is_two_half_turn_arcs_about_the_centre`
to check both the 48 ring arcs and the 12 tangent link arcs, and the two
`crates/app/tests/golden/circular_*.cl` baselines.

**Why:** On `main`, every flat Circular ring started on `+X`, so the link to
the next ring was a straight radial `G1` step at cut depth: two 90-degree
corners and, on `PassStart::Inside`, a full-stepover radial plunge into uncut
stock (~176 deg engagement on `#5872`). With `Entry3D::Helix`, `Outside` fell
back to an off-wall helix plus a straight dive link, and `Inside` placed an
externally tangent same-sense helix that reversed 180 degrees onto the first
ring. Alternating ring phase by 180 degrees makes the connecting half-circle
exact-tangent at both ends, strictly monotonic in radius inside `[min(r1, r2),
max(r1, r2)]`, smooth in cutter engagement from 0 deg (~85-94 deg peak on
`#5872` `Inside`), and confined to alternating half-planes so KeepDown level
links on `y = center.y` never cross.

**Considered and dropped:**
- Keeping all rings on `+X` with an S-curve or teardrop link: an S-curve
  reverses curvature, adds two arcs per step, and either leaves the band or
  re-cuts half of the preceding ring.
- Switching flat Circular's `Cert` globally from `Cert::Region` to
  `Cert::RingDisk`: `descent_dive::dive_point` lands `RingDisk` plunges
  directly on the rim boundary, which would mark the finished cylinder wall on
  `Entry3D::Plunge`. Keeping `Cert::Region` for plunges while reading
  `CircularDisk` for ring links and helices preserves off-wall plunges.
- Loosening `CROSSING_TOUCH` globally in `verify::laws`: that would hide real
  straight-move crossings near endpoints; restricting the exact-circle check to
  constant-radius planar XY arcs within `3e-6` mm fixes only the circle-tangency
  polygonalization artifact.

**Cost to change later:** Low. All flat Circular link and helix placement logic
lives in `crates/motion/src/machining2d/circular_flat.rs` behind the optional
`RingLinks::circular` field, with zero project-schema or non-Circular path
changes.
