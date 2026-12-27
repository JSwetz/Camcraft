## #9118 - 2D Contour: helix orbits of two rings in one band keep clear of each other

**What was decided.** `emit_band` and `emit_band_avoid` record the move index
span emitted for each ring in `ring_spans: Vec<(usize, Range<usize>)>` and pass
the slice and current ring index into `Engage` (`push_open_piece` passes `&[]`
only on `sink.first_entry`, before any ring has emitted moves). In
`contour_bore_helix::helix_onto`:

- When `BoreStep::opened` is true, `helix_onto` first reuses the exact orbit
  that the current ring itself landed at `prev_z` (when its disc still clears
  `center` and its turns fit), keeping lower levels inside their opened column.
- Otherwise, `helix_onto` leaves `main`'s `prior`-clear site untouched unless
  its actual emitted moves (`simulate_helix`, using the helix's `!a.helix_cw`
  sense) truly cross another ring's moves in `other` (`ri != ring`) under
  `verify::crossed_pairs` (which checks exact Z separation at XY meeting points).
- Only when `main`'s site truly crosses `other` does `helix_onto` search for a
  replacement site across `a.helix_radii`. A replacement is adopted only when
  its simulated full entry (helix + direct link to `e2`) is proved clear of
  `prior` and `b.moves()`, has a direct `links_to` path with no `Plunge`, and
  keeps every emitted flat feed within one stepdown (`cand_feeds_within_step`).
  If no replacement is proved safe, `helix_onto` falls back to `main`'s
  `prior`-clear site at the first fitting radius.

**Why.** In a multi-ring band (such as a pocket with an island), rings share
the same eroded bore room. Checking only `prior` (earlier bands) let a second
ring place its helix where its turns met an earlier ring's helix at the same
depth (`Warning::Crossing`). Checking whole-band projections against `other` or
moving without proving the link regressed clean jobs into `Crossing`, second-dive
plunges into solid, or over-stepdown flat feeds. Testing the simulated moves
against `verify::crossed_pairs` and gating every replacement on link, crossing,
plunge, and stepdown proofs fixes `#9118` without disturbing main-clean sites.

**Dropped.**

- Whole-band (`[top, bottom_z]`) crossing tests against `other`. Projecting
  every move of another ring over the full band depth rejected clean sites whose
  helices passed XY intersections at different Z depths.
- Unchecked replacement fallback (`.or(first)` or unproved `dive_room` sites).
  Moving to a site without proving `links_to`, crossings, and stepdown can turn
  a clean entry into a second-dive plunge or a multi-stepdown flat cut.
- Checking all of `b.moves()` without per-ring span filtering. A ring's own
  earlier moves in the band must not displace its own helix placement.

**Cost to change later.** Low: two fields on `Engage`, span tracking in
`contour.rs` and `contour_avoid_emit.rs`, and the site guard in
`contour_bore_helix.rs`.
