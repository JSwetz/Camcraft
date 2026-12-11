## #5678 - 3D Pocket: a positive Boundary offset grows the picked faces' footprint

**What was decided.** On a 3D Pocket with picked faces, a positive Boundary
offset now grows the footprint of the picks. Three limits apply:

1. The rule runs only where the positive offset is the one region control
   (`AreaControls::grows_selection`): no containment, no extension, no
   extra boundary, no open boundary. The corner style is used for the
   growth. `outer_offset` is ignored, because a closed area ignores it.
2. The grown footprint stays inside the region that the area controls give
   (the silhouette under the same offset). Thus it is never more than the
   clearing of the same operation with no picks and the same offset. The
   material of the other parts of the setup that stands above the picked
   floor is taken out of it.
3. The open-edge law (#5181) stays on in that case. It runs on the footprint
   as picked, as with no offset, and the result is united with the grown
   footprint. Thus a small offset never gives less than no offset.
4. The narrow-notch refusal of that law (#5181) reads the cutter's room
   in both growths: the open-edge growth united with the offset's growth,
   the part material standing above the floor taken out
   (`past_open_picks`, its `offset_grown` argument). Thus an open ledge
   narrower than half the tool radius is cleared where the offset gives
   the cutter room past its open side, and stays refused where it does
   not. A notch walled on three sides stays refused: its walls are still
   in the material that is taken out.
5. A path cached before this change read the footprint ungrown. The
   operation stamp of a 3D Pocket on picked faces, where
   `grows_selection` is set, gets the salt `camcraft-pocket3d-picked-offset-5678`
   (`boundary_ctx::op_stamp`), so such a cache reads Stale and does not
   post. Only that case is salted: every other saved project keeps its
   stamp (#3704).

**Why.** The help text says that the offset grows "the selection's area".
Before, `keep_region` cut the area down to the footprint as picked, and each
Boundary edit switched the open-edge law off. A picked open ledge with +7
was refused "too narrow", although it generated with no offset.

**Safety.** The level law of the 3D Pocket sections the picked model at each
plane, so a wall holds the cutter a radius off as before
(`a_positive_offset_on_a_walled_pocket_cuts_no_wall`, and the `wall_gap`
reading of the ledge tests). Where the grown footprint passes the end of a
wall, the cutter goes round that end at a radius, as the plain area law does
for an operation with no picks.

**Considered and dropped.**

- Grow the footprint for each Boundary edit that has a positive offset
  (with a containment, an extension or an extra boundary). Dropped: with
  those controls the user gives the boundary, and their old result stays
  byte for byte. A user report can open this again.
- Run the open-edge law on the grown footprint. Dropped: the centre would
  pass the grown edge by half a radius more than the offset says.
- A negative offset that shrinks the picked footprint. Not in this issue:
  the old result stays (the offset shrinks the silhouette only).
- Growth under a tilted tool axis. No 3D Pocket has a tilted plane today;
  under one the footprint stays as picked.
- Bump `GENERATOR_OUTPUT_VERSION` for the old caches. Dropped: a bump
  makes every saved cache of every operation read Stale; the scoped salt
  makes only the changed case Stale.

**Not exercised.**

- Thin dividing walls between two pockets of one part. The offset's growth
  does not take out the picked part's own material and does not keep to
  the connected piece, as the 2D Pocket's uniform Boundary offset does not.
  An offset wider than a dividing wall reaches into the unpicked pocket
  beside it. The level law still sections the model at each plane, so the
  wall itself is not cut; the cutter can clear the other pocket. The tests
  use a 30 mm wall under +3.
- A neighbouring part of the setup that stands between `bottom_z` and the
  picked floor, where `bottom_z` is set below the floor. The growth takes
  out neighbours above the floor only; the keep law of the generator
  (`keep_law`) then flags such a path.

**Cost to change later.** The rule is one method (`grows_selection`), one
function (`open_edge::grown_by_offset`) and one union in the 3D Pocket arm
of `generate.rs`. A wider rule changes the method only.
