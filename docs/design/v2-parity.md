# V2 parity: each parameter of each phase-1 kind on the V2 path planner

Part of #4023 and #4895. Issue #8186.

This file is the one inventory of the parameters of the phase-1 kinds
(`PHASE1_KINDS`, `crates/app/src/operation/planner_switch.rs:17-34`) and
their state on the V2 path planner (the path kernel, behind DEBUGGING V2
PATHS). The rows read the code on `main` at the date of the last change of
the file. An open pull request does not change a row until it merges.

The columns:

- **Old planner**: `yes` when a value of the parameter changes the path of
  the old planner, or is refused by name, under some setting of the kind
  (a field that the planner only copies, or only checks to be in range,
  is `no`). For `picks` the test checks the cell against the pick
  capability of the kind (`KindInfo::pick()`,
  `crates/app/src/operation/pick_kinds.rs`); for `stepover` and
  `optimal_load` against `PocketStrategy::steps_by_load()`. The section
  "How the old-planner column was checked" at the end has the evidence of
  each cell.
- **V2**: one of `planned` (V2 plans each value), `partly planned` (V2
  plans some values and refuses each other value by name), `refused by
  name` (V2 refuses each value that is not the default, by name),
  `ignored` (V2 does not read the parameter: the old planner reads it only
  with an option that V2 refuses by name, so while that option is off no
  value of it changes the path) or `not wired` (no V2 planner of the kind
  is on `main`).
- **What V2 does**: the values that V2 plans and the values that it refuses.
- **Law, test or code**: the code of the refusal (file and line) or a test
  that reads the parameter on V2, or `-` for a row that is `not wired`.
- **Issue**: the open issue that plans the rest. A row that V2 does not
  plan always names one.

The test `crates/app/tests/view_prefs/v2_parity.rs` (binary
`files_u_to_w`) reads this file. It fails when:

- a field of `OpParams::Contour`, `OpParams::Pocket` or
  `OpParams::Adaptive2D` (`crates/app/src/operation/types/params.rs`) has
  no row, or a row names no field. A new field of one of these three
  variants does not compile until its author names it in the test, and
  then it needs a row here;
- a row of the 2D Contour job inputs is missing or new: the test keeps
  the list of the inputs;
- a row has no state, or a record that is not a file and line range that
  exists, or a test that exists (`module::name`, a `fn name(` in that
  module's file);
- a row that V2 does not plan names no issue;
- the `picks` cell of the old planner does not match `KindInfo::pick()`,
  or a `stepover` or `optimal_load` cell does not match
  `PocketStrategy::steps_by_load()`, or a changed 2D Adaptive `stepover`
  changes the old path while its cell reads `no`;
- a phase-1 kind has no section, or a kind that has a V2 planner module in
  `crates/app/src/operation/generate/v2/` still reads `not wired`. The PR
  that adds such a module updates the section of its kind.

The test is in the `view_prefs` suite. The quick gate selects it when a
file of `crates/` changes; a change of this file alone runs it at the batch
gate and at the cut, not in the quick gate.

The paths of the code below are short forms: `app v2/contour.rs` is
`crates/app/src/operation/generate/v2/contour.rs`, and `motion
contour_v2.rs` is `crates/motion/src/machining2d/contour_v2.rs`. The tests
`planner_compare` and `planner_compare_frames` are in
`crates/app/tests/view_prefs/`, and `contour_v2_tests` is
`crates/motion/src/machining2d/contour_v2_tests.rs`.

## 2D Contour

V2 plans the inside and the outside (#7775) of picked closed walls that an
earlier pass roughed (#7774). The kind issue is #4886.

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `floor_stock` | yes | planned | subtracted from `bottom_z` by `heights::resolve_params_with` | `planner_compare_stock::v2_contour_floor_stock_leaves_exact_axial_stock_above_floor` | - |
| `stock_to_leave` | yes | planned | offsets the lap and Control compensation wall by `wall_leave`; earlier passes that cut nearer are refused by name | `contour_v2_stock_tests::stock_to_leave_keeps_exact_radial_stock_and_refuses_already_cut_wall`, `planner_compare_stock::v2_contour_stock_to_leave_leaves_exact_radial_stock_with_zero_gouge` | - |
| `clearance_z` | yes | planned | the rapid plane of the job | `contour_v2_tests::a_roughed_round_wall_gets_a_lap_to_the_wall_on_each_level` | #4886 |
| `retract_z` | yes | planned | the plane above each plunge | `contour_v2_tests::a_roughed_round_wall_gets_a_lap_to_the_wall_on_each_level` | #4886 |
| `top_z` | yes | planned | the first level | `planner_compare::v2_contour_of_a_roughed_round_pocket_neither_gouges_nor_leaves_rest` | #4886 |
| `bottom_z` | yes | planned | the last level | `planner_compare::v2_contour_of_a_roughed_round_pocket_neither_gouges_nor_leaves_rest` | #4886 |
| `stepdown` | yes | planned | the level ladder | `contour_v2_tests::a_roughed_round_wall_gets_a_lap_to_the_wall_on_each_level` | #4886 |
| `feed` | yes | planned | the feed of the leads, the lap and the flat circle of a helix entry | motion contour_v2.rs:290-292, motion contour_v2_entry.rs:120-122 | #4886 |
| `plunge_feed` | yes | planned | the feed of each plunge and of each ramp and helix descent | motion contour_v2.rs:279, motion contour_v2_entry.rs:113-119 | #4886 |
| `climb` | yes | partly planned | climb; conventional is refused | motion contour_v2.rs:80-82 | #7775 |
| `side` | yes | partly planned | Inside, Outside, and Auto that the picks decide; an outside contour needs the stock of the setup and an earlier pass round the part, and In control or Wear on it is refused by name (#7775) | motion contour_v2.rs:77-79, app v2/contour.rs:198-205, `contour_v2_side_tests::a_roughed_round_part_gets_a_clockwise_lap_round_it_on_each_level` | #7775 |
| `lead` | yes | partly planned | Arc, Perpendicular, Tangential (#8182); None and Linear where they start in cleared material, refused by name where they start in the leave; under In control and Wear the Perpendicular only (#7779) | motion contour_v2.rs:103-114, `contour_v2_lead_tests::a_lead_that_starts_in_the_leave_or_leaves_cleared_material_is_refused_by_name` | #8310 |
| `tolerance` | yes | planned | the corner places and the fit of the lap | motion contour_v2.rs:168, 178 | #4886 |
| `tab_count` | yes | planned | evenly spaced bridges below `bottom_z + tab_height`, riding at `tab_top + TAB_RIDE_LIFT`; laps filled by tabs stay uncut with a note | `contour_v2_stock_tests::tabs_cut_tab_top_whole_ride_over_bridges_and_hold_when_full`, `planner_compare_stock::v2_contour_tabs_preserve_tab_stock_below_tab_top_with_zero_gouge` | - |
| `tab_width` | yes | planned | minimum bridge width (`tab_width + D`) below the tab top | `contour_v2_stock_tests::tabs_cut_tab_top_whole_ride_over_bridges_and_hold_when_full` | - |
| `tab_height` | yes | planned | cuts the tab-top level whole and splits laps below `bottom_z + tab_height` | `contour_v2_stock_tests::tabs_cut_tab_top_whole_ride_over_bridges_and_hold_when_full` | - |
| `entry` | yes | partly planned | Plunge in cleared material; Ramp and Helix by the kernel entry stage onto the start of the lead in of the first lap of each level, each point of it in the material that the earlier passes cleared (#8183); Arc is refused | motion contour_v2.rs:85-87, motion contour_v2_entry.rs:42-70, `contour_v2_entry_tests::a_helix_and_a_ramp_entry_plan_on_a_roughed_round_wall_in_cleared_material`, `planner_compare_entry::the_ramp_and_the_helix_entry_plan_on_v1_and_on_v2_without_a_gouge` | #8324 |
| `helix_radius` | yes | planned | the radius of the Helix entry and transition; a helix that does not fit is refused by name, never a smaller one | motion contour_v2_entry.rs:52, `contour_v2_entry_tests::a_helix_wider_than_the_swept_room_is_refused_by_name` | - |
| `blend_turns` | yes | refused by name | off only | motion contour_v2.rs:88-90 | #8184 |
| `blend_radius` | yes | ignored | read only with blends, which are refused | motion contour_v2.rs:66, 88-90 | #8184 |
| `links` | yes | partly planned | the level and pass links and the stay-down limit (#7781); the Plunge, Ramp and Helix transitions (#8183, at the ramp angle and the helix pitch); the approach overlap and lead feed (#8310; the overlap is refused under In control and Wear by the old planner's door); the Arc transition and each other Lead in / Lead out approach setting that is not its default are refused | motion contour_v2.rs:100, motion contour_v2_links.rs:79-89, motion contour_v2_entry.rs:59-65, `planner_compare_frames::v2_contour_plans_each_level_link_of_the_old_planner`, `contour_v2_entry_tests::the_helix_and_the_ramp_level_transitions_plan_on_two_levels`, `contour_v2_lead_tests::an_overlap_runs_the_lap_on_past_its_start_and_is_refused_under_compensation`, `contour_v2_lead_tests::the_leads_run_at_the_lead_feed_and_the_lap_at_the_cut_feed` | #8310, #8324 |
| `tilt` | yes | refused by name | none only | app v2/contour.rs:177-179 | #7928 |
| `chain_overrides` | yes | refused by name | none only | app v2/contour.rs:185-187 | #8185 |
| `finish` | yes | planned | rough, finishing and spring bands at their radial allowances, carrying each band forward (plans round walls inside/outside and inside ellipses; outside ellipses/squares or inside squares may be refused by name at band 1/2 by the cleared-material bound); tabs and compensation are refused by name | `contour_v2_stock_tests::finish_sequence_plans_rough_finish_and_spring_bands_in_order`, `planner_compare_stock::v2_contour_finish_sequence_removes_stock_in_band_order_with_zero_gouge` | - |
| `finish_feed` | yes | planned | the feed of finishing and spring bands; non-positive or non-finite values are refused | `contour_v2_stock_tests::finish_sequence_plans_rough_finish_and_spring_bands_in_order` | - |
| `picks` | yes | refused by name | no start pick, no exit pick and no stated tab positions | motion contour_v2.rs:91-99 | #7537 |

Inputs of the job that are not fields of `OpParams::Contour`:

| Input | V2 | Code | Issue |
|---|---|---|---|
| A whole model or the stock as the source | refused by name | app v2/contour.rs:188-190, motion contour_v2.rs:72-74 | #7780 |
| Open chains | refused by name | app v2/contour.rs:192-194 | #7780 |
| A DXF sketch source | refused by name | app v2/contour.rs:153, 182 | #7780 |
| Boundary settings | refused by name | app v2/contour.rs:154, 182 | #7780 |
| 'Do not touch' items | refused by name | app v2/contour.rs:155, 182 | #7780 |
| A tool that is not a flat end mill | refused by name | app v2/contour.rs:156, 182 | #8185 |
| A rotated WCS | planned | `planner_compare_frames::v2_contour_under_a_rotated_wcs_comes_to_the_wall_in_the_setup_frame` | #4886 |
| Compensation In control or Wear | partly planned: with the Perpendicular lead only | `crates/motion/src/machining2d/contour_v2_comp.rs:68-77` | #8310 |
| Cleared material of the earlier passes | partly planned: a wall that no earlier pass cleared is refused | `contour_v2_tests::a_wall_that_no_earlier_pass_cleared_is_refused` | #7782 |

## 2D Pocket

V2 plans one closed pocket outline without islands with the Offset rings
or the Waterline, a helix entry and a finish lap (#7786). Each option that
it does not plan is refused by name. Each gap issue names the parameters
that it plans.

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `floor_stock` | yes | refused by name | 0 only | app v2/contour.rs:151, app v2/pocket.rs:122-124 | #7793 |
| `stepover` | yes | planned | the ring step of the Waterline, and of Auto that resolves to it; Offset rings step by `optimal_load` | `planner_compare_pocket::v2_pocket_of_a_round_pocket_neither_gouges_nor_leaves_stock` | #7786 |
| `stock_to_leave` | yes | refused by name | 0 only | motion pocket_v2.rs:91-93 | #7793 |
| `clearance_z` | yes | planned | the rapid plane, and the air above each level for the helix | motion pocket_v2.rs:240-245, 276 | #7786 |
| `retract_z` | yes | ignored | V2 makes no retract hop between passes: each link stays where it is proved | motion pocket_v2.rs:79-80 | #7792 |
| `top_z` | yes | planned | the first level | `planner_compare_pocket::v2_pocket_of_a_round_pocket_neither_gouges_nor_leaves_stock` | #7786 |
| `bottom_z` | yes | planned | the last level | `planner_compare_pocket::v2_pocket_of_a_round_pocket_neither_gouges_nor_leaves_stock` | #7786 |
| `stepdown` | yes | planned | the level ladder | motion pocket_v2.rs:243 | #7786 |
| `feed` | yes | planned | the feed of the rings and the lap | motion pocket_v2.rs:277 | #7786 |
| `plunge_feed` | yes | planned | the feed of the helix | motion pocket_v2.rs:277 | #7786 |
| `climb` | yes | partly planned | climb; conventional is refused | motion pocket_v2.rs:88-90 | #7795 |
| `strategy` | yes | partly planned | Offset rings, Waterline, and Auto that resolves to them; Zigzag (also by Auto) and Adaptive are refused | motion pocket_v2.rs:110-123, app v2/pocket.rs:53-55 | #7790 |
| `entry` | yes | partly planned | Helix; Plunge and Ramp are refused | motion pocket_v2.rs:94-96 | #7794 |
| `helix_radius` | yes | planned | the radius of the helix entry | motion pocket_v2.rs:237 | #7794 |
| `links` | yes | partly planned | the ramp angle of the helix, the Clearance and Auto level link, the Clearance and Retract pass link; cutter compensation, a level transition, the retract-plane and keep-down links, a helix pitch and each Lead in / Lead out approach setting that is not its default are refused | motion pocket_v2.rs:103-106, motion v2_links.rs:15-40, `planner_compare_pocket::v2_pocket_refuses_each_feature_it_does_not_plan_by_name` | #7792, #7796 |
| `optimal_load` | yes | planned | the ring step of the Offset rings (`PocketStrategy::steps_by_load`) | motion pocket_v2.rs:255 | #7786 |
| `blend_turns` | yes | refused by name | off only | motion pocket_v2.rs:97-99 | #7794 |
| `blend_radius` | yes | ignored | read only with blends, which are refused | motion pocket_v2.rs:85, 97-99 | #7794 |
| `rest` | yes | refused by name | none only | app v2/pocket.rs:125-127 | #7795 |
| `corner_relief` | yes | refused by name | the default only | motion pocket_v2.rs:100-102 | #7795 |
| `tilt` | yes | refused by name | none only | app v2/contour.rs:152, app v2/pocket.rs:122-124 | #7796, #7945 |
| `pass_start` | yes | refused by name | Auto only | app v2/pocket.rs:128-130 | #7794 |
| `picks` | no | refused by name | no start pick and no exit pick (the old planner takes none either, `PICK_OWED`) | app v2/pocket.rs:131-133 | #3325, #7794 |

Inputs of the job that are not fields, each refused by name: islands and
several outlines (motion pocket_v2.rs:226-231, #7791), a rotated WCS (app
v2/pocket.rs:119-121, `planner_compare_pocket::v2_pocket_refuses_a_rotated_wcs_by_name`,
#7796), stock above Top of Part (app v2/pocket.rs:136-138, #7795), a DXF
sketch source, Boundary settings, 'Do not touch' items and a tool that is
not a flat end mill (app v2/contour.rs:153-156, #7945). Sharp inside
corners: #7792. The entry arcs as G2/G3: #7438.

## 2D Adaptive

No V2 planner of 2D Adaptive is on `main`. The wiring is #7798 (PR #7894).

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `stepover` | no | not wired | the old planner steps by `optimal_load`; `stepover` must be above 0 and changes no path (`PocketStrategy::steps_by_load`) | - | #7798 |
| `stock_to_leave` | yes | not wired | - | - | #7801 |
| `clearance_z` | yes | not wired | - | - | #7798 |
| `retract_z` | yes | not wired | - | - | #7798 |
| `top_z` | yes | not wired | - | - | #7798, #7801 |
| `bottom_z` | yes | not wired | - | - | #7798 |
| `stepdown` | yes | not wired | - | - | #7798 |
| `feed` | yes | not wired | - | - | #7798 |
| `plunge_feed` | yes | not wired | - | - | #7798 |
| `climb` | yes | not wired | - | - | #7801 |
| `entry` | yes | not wired | - | - | #7801 |
| `helix_radius` | yes | not wired | - | - | #7801 |
| `links` | yes | not wired | - | - | #7802 |
| `optimal_load` | yes | not wired | - | - | #7798 |
| `method` | yes | not wired | - | - | #7799 |
| `troch` | yes | not wired | - | - | #7799 |
| `blend_turns` | yes | not wired | - | - | #7801 |
| `blend_radius` | yes | not wired | - | - | #7801 |
| `rest` | yes | not wired | - | - | #7801 |
| `corner_relief` | yes | not wired | - | - | #7801 |
| `tilt` | yes | not wired | - | - | #7802 |
| `pass_start` | yes | not wired | - | - | #7801 |
| `picks` | yes | not wired | the old planner takes a start pick; an exit pick is refused by name (#3327) | - | #7801 |

Inputs of the job that are not fields: straight walls, outlines that are
not star-shaped, islands and several outlines (#7800), and a rotated WCS,
compensation, Boundary, the other sources and the tool kinds (#7802). The
old planner's fallback to offset rings is #7377.

## 2D Offset

All parameters: not wired. Kind issue #4884.

## Face

All parameters: not wired. Kind issue #4885.

## Circular

All parameters: not wired. Kind issue #4888.

## Bore

All parameters: not wired. Kind issue #4889.

## Thread

All parameters: not wired. Kind issue #4890.

## Trace

All parameters: not wired. Kind issue #4891.

## Engrave

All parameters: not wired. Kind issue #4892.

## 2D Chamfer

All parameters: not wired. Kind issue #4893.

## V-Carve

All parameters: not wired. Kind issue #4894.

## Slot

All parameters: not wired. Kind issue #4896.

## Trochoidal slot

All parameters: not wired. Kind issue #4897.

## Slot Undercut

All parameters: not wired. Kind issue #4898.

## 3D Pocket

All parameters: not wired. Kind issue #4887.

## How the old-planner column was checked

Each `yes` cell of 2D Contour, 2D Pocket and 2D Adaptive was checked on
`main` (2026-12-22) with a probe. The probe generates the old path of a
picked square pocket (and of a picked round pocket for `tolerance` and
2D Adaptive `stepover`) with one value and with a second value of the
field, and compares the moves. A field that is read only under another
option was probed with that option on:

| Kind | Fields | Setting of the probe |
|---|---|---|
| 2D Contour | `retract_z` | Retract level and pass links |
| 2D Contour | `tolerance` | the round pocket (the square one has no arc to fit) |
| 2D Contour | `tab_width`, `tab_height` | tabs on |
| 2D Contour | `helix_radius` | the Helix entry |
| 2D Contour | `blend_radius` | blends on |
| 2D Contour | `finish_feed` | the finish sequence on |
| 2D Pocket | `optimal_load` | the Offset rings strategy (`steps_by_load`) |
| 2D Pocket | `pass_start` | the Waterline strategy |
| 2D Pocket, 2D Adaptive | `helix_radius`, `blend_radius` | the Helix entry, blends on |
| 2D Adaptive | `retract_z` | Retract level and pass links |
| 2D Adaptive | `plunge_feed` | the Plunge entry |
| 2D Adaptive | `troch` | the Trochoidal method |

A value that the old planner refuses by name on the probe job counts as
read: 2D Contour `side` (Outside on a hole), `tilt` of the three kinds (a
tilted plane on a picked selection), `corner_relief` of 2D Pocket and 2D
Adaptive (the relief leaves the stock), and 2D Adaptive `rest` (an entered
previous tool; the previous-operations source plans). 2D Contour
`chain_overrides` is read by the sketch contour
(`crates/app/src/operation/contour_sketch_pick.rs:328-330`) and was not
probed. The `picks` cells follow `KindInfo::pick()`.

Result: each other field changed the path. 2D Adaptive `stepover` did
not: 2 against 3 and 0.5 against 50 give the same moves on the square
pocket with Spiral, 2 against 3 with Trochoidal, and 0.5 against 3 on the
round pocket. Its cell is `no`, and the test
`v2_parity_adaptive_stepover_changes_no_old_path` keeps it so.

