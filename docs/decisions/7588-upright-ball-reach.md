## #7588 - Stock an upright ball cannot reach is not the rest of its pass

**Decided.** The finish envelope's hidden-rest half (M2.2d, #5617) now asks
whether the pass's cutter could reach a hidden top at all. For a ball whose
fluted body and shank stand at least the ball's radius wide, on a path whose
every move is upright (no lean, no turning spindle), a hidden top under the
part's own roof is beyond the reach of every pose of the cutter when the
roof stands closer above it than the wide body's length less one ball
diameter (`stock_sim::scan_reach`). What stands on such a top is read by the
same law as before (nearest ball centre less the ball, capped by the stock
standing in the recess, #5617), but in `EnvelopeReport::beyond_reach_mm`,
never in `rest_mm`. The verify names it in a new advisory,
`Warning::BeyondReach { at, mm, x, y }`, which does not hold the post. Every
milling Envelope kind's stamp (the verify's scope, as the #5617 salt) takes a
salt so a cache saved before reads Stale once.

**Why.** A 3D Finish over a part with a closed cross bore was refused at the
post: the stock filling the bore (raw stock, drilled later from the side)
read as the finish's rest, its whole height (5.99 mm for a 6 mm bore; 10.15
and 17.2 mm on two real parts). No setting of the finish could clear it -
not the picks, not the area, not the Z limits - because no top-down ball can
ever cut it. The proof: a ball touching a point `q` has its centre within
`r` of `q`, so its fluted body (radius `r`) covers the column over `q` from
`q` up to the tip plus the wide length; the tip is no lower than
`q.z - 2r`; so when the part's material over `q` starts below
`q.z + len - 2r`, every such pose stands in the part. A verdict that holds
the post must be one the operation can answer; this one never could. The
ridge law already leaves untouched columns to another operation (rest
machining, M2.3); hidden material no pose can touch is the same kind.
This reach bound is exact at zero finish tolerance: a top column within
`sqrt(2 * r * tol)` of an overhang edge still reads beyond reach, while the
finish gouge check continues to catch any cut into the roof.

**The #5617 I-section pins.** #5617 kept block stock under a flange as the
rest of a top finish and blocked the post. With the #5617 ball on its full
12 mm shank, that stock is now beyond reach: named, not blocking
(`finish3d_full_shank_ball_names_block_stock_under_flange_beyond_reach_and_posts`).
The stock-cap pins of #5617 (thin residual stock, a narrow rib, open and
overlapping stock shells, the #7088 text) still read the cap: they now run a
ball on a 10 mm shank, whose reach ends at its `2r` flutes so nothing
reads beyond, and pass unchanged. The scan-level pins (`envelope_scan_with_stock`, the M2.2d
ceiling) are unchanged: that entry keeps the old law.

**What still holds the post.** Every hidden top the law cannot prove out of
reach keeps the old reading: a leaning or rotary pass, a turning nose, a
pointed, undercut or piloted cutter, a recess taller than the wide body, an
unknown roof. On a necked ball or one on a shank narrower than the ball the
reach ends at the neck or narrow band: only a roof closer than that length
less one ball diameter reads beyond (with a neck at the flute top, `2r`
long flutes leave nothing beyond). The gouge reading is
untouched (bit for bit), as is the ridge rest of every face the pass rides.

**Considered and dropped.**
- Scope by the operation's picks or area (the line of #7262/#7269): the bore
  lies under the faces the finish picks, so an XY scope still reads it, and a
  whole-model finish has no scope at all.
- Silence (excuse the stock with no warning): the stock is real and someone
  must cut it; the advisory names where, without holding this pass.
- A reach law for leaning passes: a lean can reach under a roof; it needs the
  posed body's sweep, left to a later change.

**Cost to change.** The law is one predicate (`scan_reach::beyond`) and one
reach length (`verify::upright_reach::reach`); dropping it puts the hidden
reading back into `rest_mm`. The warning kind is one variant across the
fold, the text, the MCP finding name `beyond_reach` and the issues card.
