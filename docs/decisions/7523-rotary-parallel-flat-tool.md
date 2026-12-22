## #7523 slice 1 - Rotary Parallel takes a flat end mill and a bull nose

**Decided (recommended option taken unattended).**

1. Only the rotary half of #7523 is worked, one kind per pull request. This
   slice opens **Rotary Parallel** to a flat end mill and a bull nose
   (`tool_law::ROTARY_PARALLEL`). Rotary Contour keeps its ball door, and
   so do Rotary Offset, Flow and Guided and the five-axis kinds.

2. **The contact model.** The kind still plans its passes as ball centres
   (the laid swarf raster, radial pose). A flat or bull-nose cutter stands
   on the same radial through each ball centre, with the same pose, but
   rests where its OWN shape first touches the part:

   - In the tool frame (tip at the origin, axis `z` along the radial, which
     is square to the rotary axis), the cutter is a body of revolution with
     its bottom at `beta(q)` at lateral distance `q <= R`: 0 on the flat
     (`q <= R - c`), `c - sqrt(c^2 - (q - R + c)^2)` on a corner of radius
     `c`. A shank wider than the cutter is a second body (a flat of its
     radius whose bottom stands at the flute length).
   - A mesh point `P` is inside the cutter moved out by `t` exactly when
     `q(P) <= R` and `z(P) >= t + beta(q(P))`. So the seat is
     `t* = max f(P)`, `f = z - beta(q)`, over the mesh inside the cylinder.
     On a triangle `f` is concave (linear minus convex), so its maximum is
     at a corner, on an edge (concave in one variable: cuts between two
     tangents, or the clipped ends on a flat), at the face's tangent point
     `q* = R - c + c|g|/sqrt(1+|g|^2)` along the plane's gradient `g`, or at
     the rim point `R g/|g|` (`multiaxis::rotary_shaped_drop`, the facet
     law in `rotary_shaped_body`; facets are filed by station and azimuth,
     `rotary_shaped_grid`, and culled by a bounding sphere and by their arc
     of azimuths, `rotary_shaped_cull`). Pinned
     against closed forms (a torus on a sloped plane, a ridge, a spike, a
     wider shank) and against the ball's own radial drop when `c = R`.
   - Every point the ball program states is moved out along its own radial
     by `max(t*, 0)`: a point in the air stays; nothing moves in. The tip
     the post writes is that seated point, so the face, the rim or the
     corner - wherever `t*` was found - rests on the surface.
   - On a ROUND section (any cross-section of a surface of revolution, cut
     by planes across the axis), the cutter's slice at axial offset `dx` is
     a strip `|t| <= sqrt(R^2 - dx^2)` over `beta`, and the part's slice a
     disc, so `t = 0` is binding: the seat is the 2-D drop of the cutter's
     axial profile on the part's meridian, `max R(x) - beta(|x - x0|)`. On
     a taper the flat's rim rests on the high side, above the ball's tip:
     the ball's tip read as a flat tool's is a gouge (pinned on the taper).
     On a NON-ROUND section the same 3-D drop holds (it reads the facets,
     not a meridian), but the wrap passes that plan non-round parts are a
     swept-ball proof, so non-round parts are refused in this slice.
   - Between seated points each cut is split until it is PROVED never to
     carry the cutter deeper than the depth into the part. The depth is
     0.002 mm or the chord budget if smaller. It is the seat's own limit:
     the verifier's law (f) lets a gouge pass up to the OPERATION'S
     tolerance (`finish_tol_of`), so at a wide tolerance it would not see
     a cut that this proof let through, and the proof is pinned on its own
     (`rotary_parallel_shaped_proof_tests.rs`: the emitted feeds read
     densely by a checker that shares no code with the drop). A bull nose
     gets less at a small tolerance `t` with a corner `c`:
     `t/2 * sqrt(t/c)`, at least 0.0002 mm. The verifier reads a gouge
     ACROSS the cutter from the height `t` up, and near its flat the
     corner is so shallow that 0.001 mm of depth reads as 0.01 mm there:
     at `t` = 0.01 mm it called 458 of the proved cuts gouges (safe, but
     wrong). The proofs
     (`rotary_parallel_shaped_march`), in order:
     - a move whose cutter stays past an end of the part (its stations,
       the pose being square to the axis) is clear;
     - a move that does not turn is read as ONE swept cutter
       (`rotary_shaped_sweep`): the reach `z - u d_z - beta(q(P - u d))`
       is concave in the facet point and the share `u` of the move
       jointly, so over one facet it is concave in `u` on the interval
       where the facet meets the moving cylinder; a golden-section search
       of the drop's own law finds its peak (a cheap bound - the facet's
       highest point less the bottom at its nearest approach, the exact
       distance of a segment and a triangle in the plane - skips the
       facets that cannot reach the depth). The cutter read is the one
       eroded by the depth, so a side that grazes an end face counts by
       how deep it goes in, not by how far the tool must lift to clear it;
     - a move that turns little for its length is read as swept pieces,
       each at its middle pose, the swing to the piece's ends times the
       lever (the farthest cutter point that can stand in the part, from
       the tip) taken off the depth, while the pieces are at most 32 or
       eight times fewer than the samples would be;
     - otherwise the move is sampled (tip on its line, pose on its great
       circle, as the verifier's controller rule walks it) so densely
       that no cutter point near the part moves further between two
       samples than the margin the sample proved - the most, from half the
       cutter radius down by halves, by which the grown cutter is clear,
       else seven eighths or half the depth where the cutter eroded by
       the rest is clear.
     A move that fails splits. Between two
     points in contact the chord's middle must also stand within the
     budget of the seated middle (the rest side). Where the seat jumps
     (the face reaching an end face) no split converges: the last short
     piece is cut as a step - out along the lower end's own radial
     (clear: every height over a seat is clear), then across at the
     higher radius, which must be proved, or the move is refused by name.
     A proved point at the same tip with a new pose (the seat turning in
     place, as where a wider shank rolls over an end edge) is emitted as
     a move of its own, from the tip to the same tip. Dropped, the next
     move would turn while it travels - a motion nobody proved (a second
     pre-review found one 0.0026 mm deep with a wider shank). Kept, every
     emitted feed is proved from the pose the move before it left.
   - The proof models the tip on a straight line and the pose turning
     on its great circle. A table A axis without tool-centre-point
     control interpolates the joints instead; the ball program has the
     same gap. The post is held, so it cannot reach a machine yet; the
     slice that lifts the hold must settle it first.
   - The cutter is read a tenth of a micron narrower, so a face whose rim
     only grazes an end face - the ball pass riding down that face stands
     up to ten nanometres inside the tangent station - does not flip the
     seat from one rounding to the next. The proof's depth is on top of
     that tenth of a micron.
   - Rapids are proved wholly clear: along one radial between two clear
     ends, or sampled with the cutter grown by the step to the next
     sample. Otherwise the program is refused by name.

3. **Pass spacing.** The passes keep the ball's spacing. On a round section
   of radius `S`, two tangent faces at azimuths `g` apart leave a cusp
   `S(1/cos(g/2) - 1)`, about `S g^2/8`; two balls of radius `r` leave about
   `S(S + r) g^2/(8r)`. The flat's cusp is the ball's times `r/(S + r)`, so
   the ball's spacing law keeps the flat's cusp inside the tolerance on a
   round section, provided the face reaches the tangents' crossing
   (`S tan(g/2) <= R`). Both are measured on the fixture.

4. **Verify reads the real cutter on the rotary program.** Law (f) no
   longer says "not judged" for a flat or bull-nose cutter under
   `Mode::Rotary`: it sweeps the real cutter through every posed move
   (#7520's `posed_gouge`), so a rim or a corner inside the part is a
   `Gouge`. The rest of such a program is not measured (`RestUnjudged`),
   which holds the post by name. Any other non-ball cutter (a cone, an
   undercut) under the rotary law still reads "not judged". The level
   rest law of a Waterline (#1531) is read in `Mode::Envelope` only.

5. **Refused by name for a flat or bull-nose tool** (each pinned in
   `rotary_parallel_shaped_tests.rs`): a part that is not round (the wrap
   passes), a stock to leave, "Do not touch" items, a lead or lag angle,
   picked faces, a radial Top/Bottom band, stock held past an end of the
   model, ramped entries (so a tool that does not cut at its centre and
   needs them is refused), and any cut pose off the radial.

   Two settings that open pull requests bring to the kind are refused in
   the kernel already: a stepdown (#7472) and a pass lead (#7479). The app
   reads the kind's settings by the names the project file gives them
   (`tool_law_shaped.rs`). A setting that the list there does not know is
   refused by name, so a change that adds one is never dropped without a
   word for a flat tool, and the change still builds. The keys nested in
   a setting written as an object (a height's `reference` and `offset`,
   a radial height's `source` and `offset`, the picks' `start`, `exit`
   and `tabs`) are read the same way: a new field there could move the
   passes as surely as a new setting.

6. Ball-nose behaviour is unchanged: the ball takes the old code path, and
   the seat runs only for a flat or bull-nose tool.

7. **The seat runs in parallel parts.** Where a ball move ends depends on
   that move only, so the ends are seated first and the moves between them
   are proved as independent parts (`crate::parallel`), joined in order:
   the program is the same for any thread count. Each move is a cancel
   point and a progress step, and long proofs poll the flag inside. The
   ball planner before it is main's, unchanged.

**Dropped.**

- Planning new passes for the flat tool (constant-azimuth passes, a
  developed-surface raster): a larger change; the ball's passes with a
  seated contact are proved here and keep the slice reviewable.
- Opening Rotary Contour in the same pull request: its rings and radial
  band have their own ball assumptions; a later slice.
- Measuring the rest of a flat tool's rotary program, so that it can post.
  The post stays held by `RestUnjudged`, the same state #7520 left a flat
  swarf in. Next slice of the rotary half: measure that rest on a round
  section (the cusp law above, read by the radial field of
  `verify::rotary`), then open Contour, Offset, Flow and Guided one by one.

**Cost to change later.** Opening another rotary kind: reuse
`rotary_shaped_drop` and the seat, prove or refuse that kind's own options,
move it to a `ROTARY_PARALLEL`-style set. Letting the program post: teach
the rotary rest law the flat cutter.
