## #7213 - The staged finish Face has a pin for one lap, and its refusals are a separate issue

**Decided.** The change for #6549 (PR #6588) corrected the program of this
issue. This issue adds only the test
`a_finish_face_with_top_z_on_the_rough_floor_cuts_one_level`: a finish Face
whose Top Z is on the floor of the rough Face cuts one level, at Cut Z.
A Top Z 0.02 mm above Cut Z keeps its level: the rough left 0.127 mm, so
that lap removes material.
The same finish is refused when raw stock stands beside the part, or when
the source is the stock. #8152 has these two cases.

**Why.** The older test for a finish after a rough permits a level at Top Z,
so no test held the result of this issue. The two refusals are visible and
safe. For the measured rim case they are not necessary: the finish has the
same XY points as the rough. A correction changes the stock read that sets
the depth of the first bite. That is safety floor work, above the effort of
this issue.

**Dropped.** A correction of the stock read in this change. A test that pins
the two refusals: it would hold a result that #8152 must change.

**Cost to change.** Low: one test and its helper in
`crates/app/tests/top_z_stock_over.rs`.
