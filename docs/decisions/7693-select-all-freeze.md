## #7693 - Select all on a many-face part stops freezing the window

**What was decided.** The freeze had two halves, and each got its own fix.

*The click frame.* `geo_pick_toggle::select_all` narrows a refused whole
set with `SetOperationGeometry::pick_filter` + `PickFilter::accepts`
(`crates/app/src/commands/operation/pick_filter.rs`) instead of building one
`SetOperationGeometry` per pick. The filter resolves each named entity
once (its `Features`, its face-id set, or its sketch data) and then
answers the same question `valid_pick` answers - does this entity still
hold that feature - with no world lookup and no `Operation` clone per
pick. The one command the narrowed list is queued as still runs the whole
gate set, once, on the final set.

The rest of the path went linear too: `pick::all_pickable` dedupes with a
`HashSet` keyed on `(entity, feature)` instead of scanning its own output
(`crates/app/src/pick/feature_sel.rs`), the command's own dedupe is one
`HashSet` (`geometry.rs`), the face check in `valid_pick` reads
`model::face_ids` - a per-feature-set memo, the same Weak-keyed shape as
`chain_memo` (`crates/app/src/model/face_memo.rs`) - and the stitcher
indexes its runs by `(entity, chain)` and reuses one `in_seq` buffer
instead of scanning every run per pick and allocating per ring start
(`crates/app/src/operation/stitch.rs`).

*The frame.* `State::geo_chips` read the whole world per pick on every
frame: `model::find_by_name` per pick, `model::features_of` per pick, the
stitch walk, the rotary group walk. It is now built only when its input
changes and read from a cache on every other frame
(`crates/ui/src/geo_chip_cache.rs`, held on `State::frame_cache`, one slot
that is replaced, never a table that grows). The key is the input: the
pick list, the operation kind (`std::mem::discriminant` - the rotary
group walk behind a chip's side name), the display unit, and the two
revision counters the world's own writers bump - `model::geometry_revision`
(every `set_facets` landing and every `set_rev` restore) and
`model::model_revision` (`spawn` and `remove`) - plus the document edit
revision for the writes that are none of those (a DXF profile's data is
replaced by nine separate `schema::Sketch` writers, and a rename touches
no geometry). The revision counters are the true input; the edit revision
is the catch-all that the sibling issue-card caches also carry, never the
key on its own.

**Why.** The maintainer's measured complaint was an OS "not responding"
on a part with many faces. One command build per pick multiplied the
dedupe, the O(F) pick check, the sketch and height gates and - worst of
all - the area gate, which builds the picked region, by the number of
picks. The linear answer is to ask the cheap question once per candidate
and let the single queued command judge the set it is given.

**Counters and pins.** Two new counters, both in the style of
`model::chain_walks`: `model::name_scans()` (every `find_by_name` walk)
and `SetOperationGeometry::accepts_calls()` (every accept test). The pins
live in `crates/ui/src/egui_app/tests/selection_frame_cost.rs` and assert
counts, never clock times: a grid of pockets in three sizes, with an
operation that refuses the whole set (2D Pocket: one accept test per
candidate, at most one name lookup per candidate, the floors kept and the
walls dropped) and one that takes it (2D Contour: no accept test beyond
one per candidate, the same lookup bound). The chip list has the rule's
two halves as well: a still frame builds nothing, and a changed pick or a
geometry landing builds once.

**One lookup per body, not one per pick.** The linear fix left the press
paying three name lookups for every candidate, and the pin says at most
one. All three were the same mistake in three walks, and each is now
hoisted: the build's `valid_pick` loop resolves each body once and checks
every pick against that entity (`geometry.rs`, `valid_pick_on`), the
routing walk does the same (`operation/selection_picks.rs`,
`route_picks`), and the pick label is read from the entity the walk
already holds (`pick::geo_label_on`) instead of resolving the name again
inside `geo_label`. The drive-chain walk (`operation/selection_chains.rs`,
`drive_chains`) got the same hoist, so the kinds that ride picked edges do
not reintroduce it. Nothing about the verdict changed: every walk asks the
same question of the same entity, resolved once. The pin's bound stays as
it was - one lookup per candidate at most - because the press now spends
about a dozen for a whole part, and the doc records that the remaining
lookups are per body (the body walk, the operation, one per body in each
walk), never per pick.

**The last two walks were one function.** After that hoist a press still
spent two lookups per candidate - 1022 for 506 candidates on the 10x10
pin's grid, with the stitcher, the routing walk and the label already one
per body. Both were `sketch_model::source_profiles`, which asked "does
this pick's entity wear a DXF profile?" with a name lookup per pick, and
one press asks that question more than once: the command's sketch gate
(`source_problem`), the area gate's sketch question
(`area_sketch::is_sketch_area`) and the chain-row reconcile
(`contour_chain_rows::has_profile` via its `selected`/`has_profile` pair).
The answer depends on the name alone, so it is now read from one map per
walk (`sketch_model::is_profile`), and `source_problem`'s own "is every
pick a profile" loop reads that same map instead of resolving each pick
again. Nothing about the answer moved: the same list, in the same order,
with the same first offender named, so every predicate that asks the
question gets the verdict it got before - for one lookup per body instead
of one per pick. The pin's bound stayed where it was, one lookup per
candidate at most, which the press now meets with about a dozen lookups
for a whole part.

**The stitch run's chain id went.** The run index added by the linear fix
is keyed by `(entity, chain)` and is what dedupes picks into runs, so the
`Run` struct's own `cid` field was written and never read; clippy said so
and the field is gone rather than kept for a reader that does not exist.

**Deliberately not done.** No `ScrollArea::show_rows` virtualisation of
the chip list: with the list cached the rows cost a read, and virtualising
would change the drawn UI, which this fix must not. No change to the
stitch algorithm itself beyond the map and the buffer: the greedy
first-match walk, its ambiguity refusal and the cross-entity law are
untouched, so no selection can stitch differently. No `push_loop` rim
set: its `rims.contains(&canon)` dedupe is quadratic in the ring count
and would be the next thing to look at, but it costs one walk per region
build, not one per pick. No virtualizing of the pick list either.

**The narrowing keeps the old verdict.** A pure `valid_pick` filter would
have kept vertical walls too, and the narrowed command would then refuse
the whole set - a select-all that selected nothing. So the filter also
asks the pick door's own question (`operation/pick_door.rs`):
`pick_door` names the rule (a pocket family op refuses a ring that
projects to a line seen from above; a 2D Face op wants a floor within
`FACE_TILT_MAX_DEG`), and `PickDoor` judges one pick by it.

**Each kind of pick that bounds a ring goes through the build's ring
test.** The first form of the filter asked the door about a `Face` only, by
its normal. The review measured the gap: on a block with one horizontal
hole, the filter kept the hole wall (a `Patch`), the one queued command
said "Bore 1 projects to a line from above and bounds no area", and the
press selected nothing. A closed edge chain had the same gap. Now a face, a
smooth wall and a closed chain all go through `push_loop` and
`push_patch_ring`, the functions that the routing walk calls, on points
from the same `ring_points` and `chain_xy`. The normal test with its own
tolerance is gone. Dropped: a second collapse test for walls in the filter,
because a copy of the rule can drift from the build.

The routing walk and `valid_pick` read the smooth walls from
`model::patches` and `model::patch_rings`, the memo of #2247. Each direct
call grouped every face of the model again, one time per wall.

**The door is asked in the setup frame.** The review measured what the
model-frame read cost: on a part turned 90 deg about X in its setup, the
press selected nothing, and the status said so - "Face 1 of grid projects
to a line from above and bounds no area". The build's routing walk
(`operation/selection_picks.rs`, `route_picks`) turns each face normal by
`OpFrame::pose_in_setup` before the door judges the plane the face
projects into; the filter judged the model's own normal, so on a turned
body the two answered different questions - the filter kept the faces
level as modelled, the build refused them, and the one queued command
refused the whole narrowed list. `pickable_of` now resolves the body's
pose in the operation's setup once per body (`setup_align::pose_in`, the
read `pose_in_setup` makes) and turns the normal by it before
the door judges the face. Filter and build read one normal (`too_steep`)
and one ring (`ring_points`), and the pose costs one read per body, never
one per pick.

**The "Do not touch" list narrows too.** A pick that lands on a protected
item is refused by the build (the last door of `SetOperationGeometry::build`,
`operation::avoid_overlap_issue`), so select-all kept it and lost the whole
set to it - the review measured 10 picks before the freeze fix and 0 after,
with "'Do not touch' item grid face ... is also in the operation's machining
selection - remove it from one list". The filter now drops such a pick.
`ProtectedPicks` (`operation/avoid_overlap.rs`) resolves the faces of the
protected items one time for a press, and tests each candidate against
that set. The first form called `avoid_overlap_issue` for each candidate,
and each call resolved each protected item again by name. The two read what
a pick covers from one function (`faces_of`), and the pins compare the
filter with a build. A filter with no protected picks pays nothing.

**The feature-kind door narrows too.** `main` got a new door in the build
(#7627): a Drill, a Bore and a Thread refuse a flat face and a point at the
pick. Git merged that change with this branch without a conflict, and the
filter did not ask the new question. The audit measured it: on a block with
one hole the filter kept 7 picks, the command refused the set, and the press
selected nothing. The filter now calls `feature_kind_refusal`, the function
of the build, so a later rule in it (#7644) reaches the filter without a
change here. The answer is kept per type of feature: the rule is about the
type, and its text costs one name lookup. Dropped: one call for each pick,
which is one lookup for each refused pick; and a second function that
answers only yes or no, which the open change of #7644 would conflict with.
`PickFilter` moved to its own file, because `geometry.rs` was longer than
400 lines.

**A chain resolves with the source faces.** `main` changed how the build
finds a picked edge (#6930): a shallow crease between two source faces is one
chain, and its id resolves only with the source sides of the body. Git merged
the two changes with conflicts in `geometry.rs` and `model.rs` only, but the
filter and the pick door still read the mesh alone, so a press dropped an edge
that the build takes. `pickable_of` now reads the sides one time for each body
(`pick::chain_sides`), and the filter and `PickDoor::takes` resolve with
`model::resolve_chain_in`. Dropped: `pick::resolve_chain_of` in the filter,
which reads the source record of the body again for each pick. The pin is
`a_source_face_edge_gets_the_verdict_a_build_gives_it`.

**The gates the filter does not mirror.** Beyond the pick door and the
overlap door, the build asks five more doors about a picked set: probe,
slot, height, sketch and side. One of them - Probe - the filter mirrors
outright; the other four are questions about the SET, not about one pick,
and they are not mirrored. Each of those is asked once, by the one command
the narrowed list is queued as, and a refusal there selects nothing and
names itself - the visible outcome the head before this fix had, never a
wrong or partial selection:

- Probe: mirrored, not waved at. `pick_filter` answers `None` for a
  `Probe`, because `probe_from_picks` seeds a probe from exactly one pick
  and no narrowed list can answer that door; the press says "no faces can
  be selected". A part that offers exactly one candidate never reaches the
  filter at all - its whole set is that one pick, and the whole-set build
  already took it.
- Slot: the slot gate fits ONE slot to the picks as a bound
  (`slot_from_picks`, `slot_width_is_stated`) and then judges the tool
  against the width the set states. No per-pick verdict exists to mirror.
- Heights: `heights_gate` runs only for the params that read the selection
  (a `From: Selection` height), and such a height resolves against the
  whole list - its top or bottom. Mirroring it per candidate would need one
  height resolve per candidate, which is the build cost this fix removes.
- Sketch: the profile law (`sketch_gate`, `sketch_model::source_problem`)
  asks whether the picks are DXF profiles and whether this kind and setup
  admit them - a property of the set. The filter asks only what one pick
  names: a chain or a layer the profile actually holds (the `valid_pick`
  question).
- Side: `side_sane` and `side_pick_sane` read the ring order the resolved
  walks bound, to tell Inside from Outside. A property of the set again.

The residual is bounded, visible and a narrowing: for those kinds a press
whose whole set is refused at the door, and whose narrowed set is then
refused by one of these set-level gates, ends with nothing selected and a
status naming the gate; it can never land a set the command would refuse,
because `SetOperationGeometry` judges the entire list before anything is
written.

**Pins.** `crates/app/tests/select_all_filter.rs` compares the filter's
verdict with a real `SetOperationGeometry` build for EVERY candidate pick -
the per-candidate build the freeze fix removed, run here as the oracle.
`a_bore_wall_and_its_rims_get_the_verdict_a_build_gives_them` does it on a
block with a horizontal or an upright hole, for faces and for edges, for
the pocket family, 2D Face and 2D Contour, and the set that the filter
keeps must land. `a_turned_upright_hole_is_judged_as_a_horizontal_one`
turns that block in its setup.
`a_hole_kind_keeps_the_walls_and_drops_the_flat_faces_and_points` does it
for a Drill, a Bore and a Thread, for faces, edges and points, with a count
of name lookups.
`a_protected_bore_wall_is_resolved_once_for_the_whole_press` counts name
lookups and patch groupings with a protected wall.
`a_turned_body_keeps_the_verdict_a_build_gives_each_pick` pins a
grid of pockets on a part turned a quarter turn about X in its setup, for a
2D Pocket and a 2D Face, and says the faces the door keeps are the ones
level in the SETUP and none of them level as modelled.
`a_do_not_touch_pick_is_dropped_by_the_filter_as_a_build_drops_it` pins a
grid whose second floor is protected: that pick is dropped by the filter,
the build names it, and the floors it does not protect stay selectable. The
freeze pin in `crates/ui/src/egui_app/tests/selection_frame_cost.rs` holds
unchanged - one accept test per candidate and at most one name lookup per
candidate.

**The mirror's own drift.** The ring test is not mirrored: the filter and
the build call the same functions. `pick_door` names which kinds have a
door. If `selection_refusal` gets a new door, `pick_door` has to follow,
and the pins above go red when the filter and a build disagree about a
candidate.
