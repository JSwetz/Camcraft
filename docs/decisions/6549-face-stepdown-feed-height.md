## #6549 - Face stages by its stepdown and rapids to a feed height

**Decided.**

1. A Face with a stepdown uses the stock top when Top Z is empty. With both
   heights absent, it refuses the stepdown. An explicit Top Z below known
   stock stays the first level only when that first bite fits the stepdown.
   `stepdown_without_top_z_cuts_two_half_millimetre_passes`,
   `stock_within_one_stepdown_stays_one_level`,
   `a_stepdown_with_neither_stock_nor_top_refuses`, and
   `a_top_below_stock_must_still_obey_the_first_stepdown` pin these cases.
2. Clearance must be strictly above the first cut level. A Face with a
   stepdown also needs clearance at or above the material top. The staged
   ladder refuses if a step cannot advance at its actual Z, exceeds the pass
   budget, or leaves less than the posting separation margin between levels
   or between clearance and the first cut level. `face_stage.rs` defines the
   margin in `MIN_LEVEL_GAP`. `auto_staging_refuses_a_first_cut_at_or_above_clearance`,
   `auto_staging_checks_the_material_even_when_the_first_cut_is_below_clearance`,
   `face_ladder_cannot_lose_a_level_to_tolerance_or_post_rounding`, and
   `stepdown_must_advance_at_the_actual_coordinate_without_a_deeper_bite` pin
   the clearance, separation, and progress cases.
3. Each plunge uses the default plunge height over the known material,
   capped at clearance (`DEFAULT_PLUNGE_HEIGHT` in `approach.rs`). The
   previous cut level can lower the material estimate when both levels are
   unobstructed. Otherwise the plunge uses the stock top, or starts at
   clearance if stock is unknown.
   `plunge_rapids_to_the_feed_height_over_the_stock` and
   `a_keepout_on_the_level_feeds_from_the_stock_top_not_the_level_above` pin
   the rapid stops.
4. The project stamp writes a scoped Face salt. The pin
   `the_6549_salt_moves_a_face_stamp_and_no_other_kind` compares the old and
   new stamp for Face and an unrelated 3D Pocket.
5. A lower level never cuts where the level above was kept out. Each
   level uses its own keep-out joined with the keep-out of the level above
   (`nested` in `face_keep.rs`). The keep-outs of real 3D items are
   polygonized again at each level, so two nested keep-outs differ by
   slivers some micrometres wide. A loss narrower than twice
   `KEEP_JITTER` (0.05 mm, `face_keep.rs`) is that jitter, and the join
   covers it. A wider loss refuses with "Face keep-out reopens material
   skipped by the previous level".
   `a_lower_level_cannot_reopen_stock_that_the_previous_level_skipped`,
   `a_keepout_that_loses_more_than_jitter_refuses`,
   `the_jitter_edge_is_twice_keep_jitter` and
   `polygon_jitter_between_levels_faces_and_keeps_the_upper_keepout` pin
   the refusal, the jitter and the join. The four tests in
   `crates/app/tests/do_not_touch_face/staged.rs` pin a staged Face beside
   an upright 24-sided pin, a box turned 15 degrees, a tilted clamp and a
   tilted clamp outside the plate, each with and without Top Z.
6. Stock over Top Z counts only when it is over by more than the
   rounding tolerance of `levels::stock_over` (1e-9 times |Top Z|, at
   least 1e-9 mm). A tilted frame can put the stock top a few ULP over the
   exact Top Z; this adds no zero-depth level.
   `stock_over_top_z_by_rounding_only_adds_no_air_level` pins it.
7. A Face reads the stock top that earlier operations left (#5641, the
   same read as Pocket). The first read is over the box of the facer's
   turned region grown by twice the tool diameter (`face_reach` in
   `top_stock/face_top.rs`). A run-on to air of a tool that is not
   centre-cutting can leave that box. So `settle` reads the stock again
   over the box of every move of the final path that can cut (all moves
   but the rapids that do not go down), grown by the tool radius plus the
   larger of the radius and half the stepover. When that read is higher,
   the Face is staged again from it, at most `SETTLE_TRIES` (4) times, and
   then refuses by name. A read that fails after a lowered first read
   refuses by name too. `a_finish_face_whose_run_on_crosses_a_rim_stages_from_the_rim`
   pins this, and `a_centre_cutting_finish_face_inside_the_rim_stages_from_the_rough`
   is the control.
   Only an upright Face of a model on box stock, after an earlier
   operation, reads it. A Face of the stock itself keeps the stock top, as
   a Pocket of the stock does (`remaining_top!` in `generate.rs`).
   `a_finish_face_after_a_rough_face_stages_from_the_stock_the_rough_left`
   pins a finish Face after a rough Face.
8. A Face with a stepdown has the fixed engagement (stepdown, stepover)
   with or without Top Z, so the spindle-power check covers a Face staged
   from the stock top (`cutting.rs`).
   `a_face_staged_from_the_stock_top_has_its_stepdown_engagement` pins it.
9. In the indexed guide, raise clearance and Top Z while keeping the stock
   and stepdown. This keeps the first pass within the selected stepdown.
   The guide identifies the screenshot as historical and shows the
   regenerated warning count beside it. The saved setup and warning count
   are pinned in `site/tests/test_guide_images.py`.

**Why.** MCP and saved files can provide a stepdown alone. The stock top
gives Face the material bound needed to honor it. A rounded-away level or
a previously skipped patch could leave a deeper cut than the user entered.
A feed height shortens the feed move through air above the material.

**Why (5 to 8).** The review of head a6c8a05c0 found that the exact
nesting check refused valid setups beside a round pin, a turned box and
tilted clamps. The join keeps the safety property for each caller. The
refusal stays for a keep-out that really shrinks. A two-Face rough and
finish refused against stock that the rough had cut. The pre-review of
head abcb42420 found that the first read alone missed a rim of stock
under the run-on of a tool that is not centre-cutting: the first level
fed 3.75 mm deep where 0.25 mm was set. A staged Face had
no power estimate.

**Dropped.** Requiring explicit Top Z for every stepdown would exclude files
with a sufficient stock bound. Using a configurable plunge height would
add an approach parameter to the Face API and its callers. Guessing a depth
when both height inputs are absent could exceed the requested stepdown.
Increasing the indexed guide's stepdown would remove the original depth
limit from the example. A keep-out built in the app as one union over all
levels would leave the kernel check exact for app keep-outs only, and
`generate.rs` cannot grow. A keep-out clipped to the facing band would
not cover a keep-out that shrinks inside the band. The raw stock top for a
finish Face would keep the false refusal. A read over the whole raw
stock footprint would be safe but would stage every Face beside any
uncut stock from the raw top. No new cache salt: the join
changes only setups that this PR refused before, and the earlier-stock
read follows the operations ahead, which the Face stamp already digests
(`drill_prior::reads_prior`).

**Cost to change.** The level and feed-height rules live in `face_stage.rs`
and the keep-out join lives in `face_keep.rs`. A change to generated
moves needs a cache stamp update and a check of the shipped Face caches.

## #6549 - Face Heights UI: before and after images

**Decided:** the PR shows before and after images of the Face Heights page
at 1280 x 720. The maintainer first waived the images for head
a6c8a05c01fb5fcef76c4b48f955cb85c17896ae. For head
abcb42420490a707c6e0130e9b782207f72c5a69 he required them, and the
waiver no longer holds.

**Why:** the maintainer's line on PR #6588 requires the images. A UI test
also pins the checkbox state, the saved stepdown, and the setting and
clearing of Top Z.

**Dropped:** the image waiver.

**Cost to change later:** none.
