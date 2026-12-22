## #8063 - an include that limits nothing leaves the path of a 3D Finish as it is; its refusal is left open

- **Decided.** A 3D Finish with an include boundary is clipped only when the area controls take something away. When
  the resolved area still holds all of the operation's own area and nothing is forbidden (no exclude, no far side of
  an open boundary), no clip runs, and the path is the path without the include, move for move
  (`boundary_include::takes_nothing`). The hidden-rest scope of a pattern copy follows the same answer.
- **Why.** The clip is not neutral where it removes no area. The finish's rings round the part's convex corners in arcs
  of the tool radius, on the outline of the clip area itself. An arc that crosses that outline is cut into chords at the
  finish tolerance (`finish_clip::runs`), and each chord runs inside its arc, so into the corner. On the issue's 40 mm
  relief (tolerance 0.05): 629 arcs become 538, 238 plunges where there were 90, and the ball goes up to 0.048 mm into
  the corners. The verdict's 0.02 mm at one corner is that real cut, read on its own grid.
- **Saved projects.** One that holds such an include opens as before. Its cached path reads Stale once (a salt on a 3D
  Finish with an include, `stamp_salts.rs`), so a clipped path never posts; generated again it is the whole path.
  No other operation's stamp moves.
- **Not changed: no refusal.** The record of #5640 ("Considered and dropped") leaves the finish family out of the
  refusal of an include that adds no area, and names such an include on a finish pass as pinned harmless
  (`setup_align_3d`: picked faces with an include of the same faces must generate and post). It also drops a refusal at
  `set_operation_area`, because that door does not compute the area. This fix makes the "harmless" true again. The
  control still reads as a limit that is not there.
- **For the maintainer.** (a) Keep it accepted. (b) Refuse it at generation, as for the pocket family: one condition
  in `boundary_include::apply_includes`, a message that names the exclude boundary and the picked faces, and a changed
  expectation in `setup_align_3d`. (c) Accept it with a path note that says it limits nothing.
- **Found, not changed.** The same clip still chords arcs where an area does limit the path, and where another control
  limits nothing without an include (containment `outside`). See the PR for the measurements.
