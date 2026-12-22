## #7985 - Rotary Guided and Rotary Flow leads read the whole tool column

The tool-column check of a tangential lead (#6762 part 2, #7506) had two
gaps, found while #7501 closed the same gap in its own reader for the
Rotary Parallel and Contour leads:

- **The upper tool.** Each band stopped at `(hop - rho) + r` along the
  pose. A pose that leans off a lead point's own radial climbs slower
  than the radial, so the flute above that length was never read.
  A shank or holder wider than the ball adds to it: leaned, its near
  side reaches back in under the hop from a stretch that starts past it
  (found by the review of #7538 on that PR's longer reach, `to_hop`).
- **The middle of a chord.** The column was read at the chord ends only.
  A thin feature between two ends was missed.

Rotary Flow gave its leads no tool at all, so they had no column read.

**What was decided**

1. **One shared reader, in a new module.** `multiaxis::rotary_lead_column`
   holds the law of #7501's `rotary_lead_posed_column` (head
   `12337c098f`): the ball out to the link cylinder (never past the flute
   top), the flute, each shank
   and holder band of the real [`Cutter`], and every stretch between them,
   each grown by the stock to leave, read over the sheet each chord sweeps
   and over each piece of a pose blend. `Column::read` takes the inputs that
   #7501's `Plan::column` has: `(r, s, cutter, tol, model)` (and
   `grown`, the leave a grown cutter already carries, item 8), the axis
   radius of a point, the chain, the link-cylinder radius and the join. It
   returns the words of the note and the name of the span that came too
   near, which #7501 puts in its own "grown ball" words.
2. **The Rotary Guided and Rotary Flow leads read it.** `rotary_lead::Body`
   now holds the tool's `Cutter`, and `Emitter::plan_in` / `plan_out` read
   the plunge (or the lift), the turn in the air and the circle. The pass's
   first chord is not the lead's, so it is not read here (#7501's rule).
   `rotary_flow` gives its driver the tool, so a Rotary Flow lead gets the
   same read.
3. **No facet is excused at the join.** #7501 lets a facet stand as near
   to a step that ends on the pass's station as it stands to the station
   itself. The old Guided column did not, so taking that rule here would
   loosen a guard. The exception is an option of the reader (`join:
   Some(..)`), covered by its own unit test; the Guided and Flow leads
   pass `None`, and a pin holds that.
4. **The stack runs on to the hop.** Past the top of the holder, the top
   radius is read up to `(hop - rho) + r`. The old Guided column did this,
   so nothing it read goes unread now. On a tool taller than the climb to
   the hop (every tool in the fixtures) it changes nothing, so #7501's
   reader keeps its result when it moves to this module.
5. **Each band is the cylinder it is (#8018's review).** The first head
   read the ball's radius up to the link cylinder, past the flute top,
   and read each band as a capsule, so a holder's flat foot read as a
   hemisphere that reached below it. Both refused leads that the tool
   clears: a necked tool beside a flange its shank stands clear of, and
   a stub in a 63 mm holder over a bare bar. The ball's span now stops
   at the flute top, and a span that starts above the ball centre reads
   only what stands above the plane its foot sweeps (lowered by the
   pose blend's charge and by the tilt of its rim), so a face wholly
   under it is left to the span below. The ball and the flute keep their
   round end. This is still a superset of the tool: a face across the
   foot plane is read by its part above it against the whole sheet.
6. **The pose blend is read adaptively (#8018's review).** The first head
   cut every blended step into `reach * turn / tol` pieces (up to 4096),
   and each piece scanned every facet: a leaned Rotary Flow lead cost up
   to ten times main's whole program on a dense mesh. Now the step is
   read as one piece with the whole charge first; a piece that comes
   short is halved, down to the same piece length as before, and each
   half reads only the faces that its parent's box screen (widened by
   the parent's charge) left. A piece that proves needs no halving: its
   charge already covers every pose the blend holds over it.
7. **The stock to leave grows the whole tool.** The leave kernels plan with
   `rotary_leave::grown`, which grew the ball only, so the shank and holder
   were read against the bare part. It now grows the flute length by `s`
   (its tip stands `s` lower, so the flute top stays where the real one is)
   and the shank and holder by `s` in radius. In these kernels the lead
   column is the only reader of the grown tool's three fields: the
   stepdown's air read (#7574) stacks the real tool.
8. **The stock to leave also lowers each flat foot (#8018's second
   review).** Item 7 alone grew the radii, not the whole tool: the grown
   solid is the real tool's Minkowski sum, so a band's foot stands `s`
   under the real foot, and the flat-foot read of item 5 clipped each
   face at the real foot plane. A face less than `s` under a wide shank
   or holder, outside the narrower span below, was read by neither, and
   Rotary Guided wrote leads that `main` refused, up to 0.35 mm into the
   layer the operation leaves (a 16 mm shank over a 4 mm flute kept
   0.311 mm of 0.5). Now the leave kernels state `s` to the reader
   (`Body::leaving`, carried to the kernel core as a plain argument) and
   `Column` lowers each flat foot by its `s` and by the `grown` leave the
   cutter already carries. A cylinder `s` wider whose foot stands `s`
   lower holds the Minkowski sum of the real band, so the read is again a
   superset of the grown tool.
   - One limit, for #7538 and #7501 to keep in mind: on a lead move whose
     pose turns, the posted tool can stand up to `s * (1 - cos(theta / 2))`
     nearer the part than the column's model, because `lay_down` moves
     each tip along its own end pose. No posted lead move turns today
     (largest turn 0.00 degrees over 9,146 judged fuzz cases).
   - Chosen over reading every band as a capsule when `s > 0`: a capsule
     reaches a whole radius under the foot, and would bring back item 5's
     false refusals (a wide holder over a bare bar) whenever a stock to
     leave is set; lowering by `s` reads exactly the grown solid's foot.
   - A `Column` built with the real tool and `s > 0` (#7501's
     `Plan::column` once it calls this reader) gets the same lowering
     from `s`, so it does not inherit the gap.

**The join with #7501.** #7501 is not merged. This PR does not stack on
it: a stack would tie this fix to #7501's review, and #7501 has a large
diff of its own (UI, project file, two kinds). The join later is a
deletion: `rotary_lead_posed_column.rs` loses its spans, sheet and
shortfall functions, and `Plan::column` calls `Column::read` with
`r = self.r`, `s = self.g - self.r`, its cutter, tolerance and model, and
puts the span name into its own grown-ball suffix. It passes
`Some(join)`. Its tests move here
or stay as they are.

**Why not only patch the old reader.** A second law for the same column
would need the same review again, and would drift from #7501's.

**Behaviour**

- A lead that the column cannot prove keeps its plunge or lift, and the
  note names the pass and the part of the tool, in the words of #7506
  ("the tool", "the shank", "the holder"). No guard is looser: every
  stretch the old column read is still read, at the same or a larger
  radius.
- A lead on a part with no obstacle posts the same program (pinned with
  digests read off `main`).
- A lead that was written before can now be left out where the tool
  above it comes nearer the part than its own radius at that height:
  in the middle of a chord, over the turn in the air, past the old reach
  of a leaned pose, or with the stock to leave. The read is still
  conservative where a band's sheet is wider than the tool (a face
  across a band's foot plane, a band read over the whole sheet of a
  piece), so a few clean leads that `main` wrote are still left out; the
  PR body has the count from a seeded fuzz with an independent checker.

**Rotary Flow on `main` is kernel-only.** The Flow operation still passes
`RotaryLead::None`; #7538 gives it the option. #7538 also adds its own
`with_column` call and a longer reach for a leaned pose (`to_hop`). Both
are covered here: `rotary_flow` already gives its leads the tool, and the
reader reads the whole stack whatever the lean, so there is no reach left
to choose. #7538's refusals of a lead with a stock to leave or a stepdown
stay as they are (#7839).

**Considered and dropped**

- Reading the plunge column of a lead only at its ends, as before. The
  plunge is part of the lead chain, and #7501 reads it.
- A new `leave` field on `RotaryGuidedParams`. It would change a public
  struct that ten call sites build. The grown tool carries the leave in
  its radii, not under its feet (item 8), so the leave kernels pass it as
  an argument to the kernel core instead.

**Cost to change later.** Small. The reader has one entry point and two
callers. If #7501 merges first, its own reader is a copy of this module
and can be replaced by it in a small follow-up.
