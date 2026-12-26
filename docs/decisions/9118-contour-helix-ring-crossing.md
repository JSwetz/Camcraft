## #9118 - 2D Contour: helix orbits of two rings in one band keep clear of each other

**What was decided.** `emit_band` and `emit_band_avoid` record the move index
span emitted for each ring in `ring_spans: Vec<(usize, Range<usize>)>` and pass
the slice and current ring index into `Engage`. `contour_bore_helix::helix_onto`
checks each candidate orbit against both earlier bands (`prior`) and the moves
of other rings in the current band, using the helix's actual arc direction
(`!a.helix_cw`). When `BoreStep::opened` is true, `helix_onto` first reuses the
orbit that the current ring itself landed at `prev_z` (when its disc still
clears `center`), preserving the same-site-across-levels contract even as
`other` grows with later rings.

**Why.** When a band has multiple rings (for example, a pocket with an island),
two rings share the same eroded bore room. Checking only `prior` (earlier bands)
let a later ring place its helix on a circle that intersected an earlier ring's
helix in the same band; when `#8923` split a helix into parts with different
pitches, the two turns met at the same depth and triggered `Warning::Crossing`.
Tracking spans per ring index structurally excludes the current ring's own
moves, so a lower level of the same ring never rejects its own opened orbit or
dive link.

**Dropped.**

- Checking all of `b.moves()` while filtering only same-circle arcs. A ring's
  own dive link from `dive_room` can cross its own circle, which would cause a
  lower level to reject its opened orbit when tested over `[top, bottom_z]`.
- Reusing other rings' orbits via `earlier_orbits` within the same band.
  Keeping `earlier_orbits` scoped to earlier bands avoids coupling one ring's
  opened column to another ring's dive link on lower levels.

**Cost to change later.** Low: two fields on `Engage`, span tracking in
`contour.rs` and `contour_avoid_emit.rs`, and `orbit_crosses` in
`contour_bore_helix.rs`.
