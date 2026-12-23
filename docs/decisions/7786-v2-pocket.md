## #7786 - 2D Pocket on the V2 path planner

**Decided.**

- Under `DEBUGGING V2 PATHS`, 2D Pocket plans with `pocket_recipe`, one call
  for each level of the old ladder (`cut_levels_for`). The old planner stays
  the default, and its arm is not edited.
- Each level becomes kernel steps (the helix, each ring joined by a
  stay-down link, an exit, then each finish lap from a plunge in the area
  that the rings cleared) and `kernel_emit` writes the moves.
- The rows recipe (Zigzag) is incomplete (no finish lap), so it is refused.
  Auto runs where `PocketStrategy::resolve` picks rings.
- **The stock is never assumed cleared.** The load reading takes solid
  material everywhere. No earlier operation is credited. Stock above Top of
  Part is refused.
- **One pocket outline with no island.** The recipe has one seed, so a
  second piece would not be cut. Round an island the rings guide refused
  each case tried (no opening for a full ring, or a load over the step), and
  no law reads an island path, so an island is refused before the recipe.
- A lift between two rings is refused: the next ring has no proved entry.
- **Posting is held** (**Path kernel on main**), with the note and the gate
  of #7774.

**New numbers** (the operation has no field for them).

| Number | Value | Why |
|---|---|---|
| finish allowance | 0.2 mm | the recipe's `leave`: the rings leave it and the finish lap removes it; the K0 control value |
| tolerance | 0.001 mm | the value of the c3 laws |
| lead in and lead out | arc, radius = tool radius, quarter turn in, no lift, no overlap | the tool's own size |
| helix start | 0.5 mm above Top of Part (less where the clearance plane is lower) | the tool feeds, never rapids, under the clearance plane |

**Operation parameters, field by field.**

| Field | V2 |
|---|---|
| `strategy` | Waterline, Offset rings, Auto where it picks rings; Zigzag refused; Adaptive retired |
| `stepover`, `optimal_load` | supported (the ring step) |
| `stepdown`, `feed`, `plunge_feed` | supported; the helix runs at the plunge feed |
| `clearance_z`, `top_z`, `bottom_z` | supported |
| `retract_z` | not read: V2 makes no hop between cuts |
| `climb` | true supported; false refused |
| `entry` | Helix only; else refused |
| `helix_radius`, `links.ramp_angle` | supported |
| `stock_to_leave`, `floor_stock` | 0 only; else refused |
| `blend_turns` | false only; else refused |
| `blend_radius` | irrelevant without blends |
| `corner_relief` | off only; else refused |
| `rest` | off only; else refused |
| `tilt`, rotated WCS | refused |
| `pass_start` | Auto only; else refused |
| `picks` | refused when not empty |
| `links.level` | Clearance, Auto; else refused |
| `links.pass` | Clearance, Retract (no lift is made); else refused |
| `links.transition` | none only; else refused |
| `links.helix_pitch` | 0 only; else refused |
| `links.max_stay_down` | irrelevant: the recipe's link proof decides |
| `links.approach.compensation` | In computer only; else refused |
| `links.approach.equal_steps` | supported (the level ladder) |
| `links.approach.*` set by the app | irrelevant |
| each other `links.approach.*` (pre-drilled entry too) | default only; else refused |
| Boundary settings, open boundary, 'Do not touch', DXF sketch | refused (the sketch and Boundary refusals read at the source, see below) |
| tool | flat end mill only |
| stock above Top of Part | refused |
| two or more pocket outlines, islands | refused |

**Refused by the kernel stages**, by their own names: a sharp inside corner
(a rectangular pocket), and each outline where the rings, the helix or the
finish lap do not fit.

**Shared with #7774.** `supported_links` moved to
`machining2d/v2_links.rs`; `common_refusal` in `operation/generate/v2/contour.rs`
holds the job settings that both kinds refuse. Since #7779 (In control and
Wear on a straight lead) the contour keeps its own link check, which lets
those compensations through; the pocket still refuses each compensation
other than In computer through `v2_links`.

**Dropped.**

- Credit for the cuts of earlier operations: a load read low is not safe.
- An entry after a lifted link: nothing proves the column there.

**Refusals read at the source** (review 6433332861 of #7894, live on this
PR too). The area context is consumed by the region before the V2 arms
(`area.take()` in `generate`), and a DXF sketch of an area kind resolves into
the region, not into the contour's sketch slot. So the Boundary and sketch
guards of the V2 arms read nothing, and V2 planned both silently. Now
`JobPlanner::of` records both at the source (`op.area.has_boundary_edits()`,
`sketch_model::source_profiles`), the Contour and Pocket arms read them, and
the pocket adapter refuses each option before it resolves the walls. Pins:
`v2_pocket_refuses_boundary_settings_by_name` (an offset, a containment) and
`v2_pocket_refuses_a_dxf_sketch_source_by_name` (a picked DXF layer); with the
old guards each one goes red (V2 returns a path). Dropped: a new field in
`GenJob` (`job.rs` is at its line limit), and skipping the region controls
for V2 jobs (the refusal comes first now, so nothing runs on a refused job).

**Mutations.** Each one turned a law red and was reverted: no finish lap
(uncut stock); a plan for a tool of 0.8 of the radius (gouge); islands let
through; stock above Top of Part let through; the rings not started near
the tool (a lift); the experimental note changed (the post hold).

**Not covered.** Gap issues of #4895 (`pathkernel.v2`): #7790 (zigzag rows),
#7791 (islands, several outlines), #7792 (sharp corners, lifted links),
#7793 (leave, floor stock, stock above the top), #7794 (entries, approach,
picks, pass start, blends), #7795 (conventional, rest, corner relief), #7796
(tilt, WCS, links, sources, Boundary, tool kinds).

**The planner stamp (#8181).** `OpType::Pocket` is in `V2_PLANNED` and has
its V2 arm. The stamp digests the choice only for a 2D Pocket that V2 does
not refuse by a setting of the operation (`settings_planned`, over the same
checks as the plan). Cause: the V2 Contour needs a roughing ahead of it, a
2D Pocket with stock to leave, and V2 refuses that pocket. With a stamp by
kind alone the v1 roughing was Stale under V2 with no way to make it
current, so no job with a V2 Contour could be simulated (six tests were
red). This is point 3 of `8181-planner-stamp.md`: no Stale mark where V2 can
never replace the path. A pocket that V2 refuses for the job and not for a
setting (an island, Boundary, a rotated WCS, stock above the top) is Stale
under V2, and current again when the choice is off. Dropped: a stamp by kind
alone; a stamp that plans first (the stamp is read live, a plan is slow).

**Cost to change later.** Low: one adapter module, one app module, one arm.

### The file layout (review of `b6b84eb69`, **400-line files**)

- **Decided.** The V2 Pocket arm of `generate.rs` is one call to
  `generate/v2/pocket.rs` (it replaces `operation/v2_pocket.rs`), as for
  2D Contour on #7785. The walls are a closure, so the Adaptive refusal
  still comes before the region. The test module `planner_compare_pocket`
  is a child of `planner_compare.rs`, so `tests/view_prefs.rs` keeps its
  line count.
