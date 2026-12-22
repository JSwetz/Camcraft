## #8211 - The Face ladder puts a rest under the post gap into the last bite

A new Face (#7910) was refused on common STL sizes: an STL file holds the
part top as f32, a little under the nominal size, so a stock stated in whole
steps over it left a rest of about 2e-7 mm under the last full step, and the
ladder refused it as levels too close to post.

**Decided.**

1. **The last bite takes the rest** (`next_level` in
   `machining2d/face_stage.rs`): when the rest after one more full step is
   under the post gap (`MIN_LEVEL_GAP`, 0.01 mm), the ladder ends on Cut Z.
   The bite is then the stepdown plus that rest, never more; no level stands
   nearer than the gap. It is the first option of the reviewer's proposal.
   The rest must also be at most 2% of the stepdown (`MAX_REST_SHARE`, on
   the review of #8214): with a fine stepdown (0.02 mm and less) a rest under
   0.01 mm is a large share of the bite, and it is still refused by name.
2. **A gap that the user sets is still refused by name.** A Top Z less than
   the gap over Cut Z still gives "Face levels are too close to post as
   distinct heights"; the clearance-plane check is the same as before.

**Dropped.** Equal steps over the whole span: each bite would stay at or
under the stepdown, but a 2e-7 mm rest would add one pass and move each
level off the whole-step heights that the user reads. The rest is under
0.01 mm, at most 2% of the 0.5 mm default, far inside the load of a facing
cut.

**Replaces a limit of #7910.** The known limit of `7910-face-default.md`
("a layer that is a whole number of steps plus less than 0.01 mm refuses by
name") holds now only for a rest over 2% of the stepdown.

**Changed behaviour.** A stock top 0.0003 mm over one stepdown (the old pin
`face_ladder_cannot_lose_a_level_to_tolerance_or_post_rounding`) was
refused and now cuts one level, 0.5003 mm deep.

**Pins.** `face_stage::a_rest_at_the_gap_or_over_two_percent_of_the_stepdown_is_no_part_of_the_last_bite`
(0.51 mm over 0.5 mm is two levels; 0.005 mm over a 0.02 mm stepdown refuses),
`face_default::a_default_face_over_common_stl_sizes_generates_to_the_part_top`
(the sizes of the issue, part tops in f32; red without the fix),
`face_stage::a_rest_under_the_post_gap_goes_into_the_last_bite`, and the
changed `face_stage::face_ladder_cannot_lose_a_level_to_tolerance_or_post_rounding`
(red without the fix).
