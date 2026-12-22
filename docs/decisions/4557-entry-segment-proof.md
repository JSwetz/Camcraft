## #4557 - Entry::led proves each descent stretch, and a hole entry checks the plunge

**What was decided.**
- `Entry::led` (the one public constructor of an entry) now tests the
  open path "last approach point, then each descent point" against the
  place of the proof. Each vertex must hold, as before. In a proved area,
  each stretch must also stay in the area grown by two kernel tolerances
  (`SEG_TOL`, 2 nm). A disk (a pre-drilled hole) is convex, so its held
  vertices are enough. A failed stretch gives `OFF_PROOF`.
- A `Proof::InHole` whose hole radius is less than the tool radius, with a
  tool that cannot plunge, gives the new reason `HOLE_NEEDS_PLUNGE`. This is
  the same rule as the pre-drilled stage (`entry/hole.rs`).

**Why.** Two vertices on the two sides of a notch or a hole passed, but
the straight move between them left the proved place. A caller that
builds an `Entry` by hand had no guard.

**Considered and dropped.**
- Sampling the stretches at points: it cannot prove a stretch, it can only
  miss a thin spike of a hole.
- Testing the outside pieces of the clip by their midpoints: the deepest
  point of an outside piece is not always at its middle.
- A plain `holds_path` on the area without growth: a stretch on the
  boundary is then decided by the half-open rule of `Region::contains`, and
  the column entry at a corner of its area would be refused.
- Reusing `PLUNGE_NOT_ALLOWED` for the hole: its text names the user's
  choice of a plunge, which is not the cause here.

**Cost to change later.** Small: the test is in `Place::holds_path` in
`crates/pathkernel/src/entry/proof.rs`. The area offset runs only when the
path has two or more distinct points (ramp and helix entries); the air,
column, hole and plunge entries go straight down and skip it.
