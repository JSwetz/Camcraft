## #7780 - V2 2D Contour: open chains, sketch and model sources, Boundary settings and 'Do not touch'

**Decided.** Under `DEBUGGING V2 PATHS`, 2D Contour now plans closed inside DXF
sketch walls, closed-region Boundary settings, and 'Do not touch' items. Open
chains, open boundaries, Limit boundaries that cut a ring open, and whole-model
or stock sources stay refused by name, with the reasons below.

| Source or control | V2 | Proof or reason |
|---|---|---|
| DXF sketch source (closed, Inside, climb) | planned | `generate` resolves and rotates `SketchContourPlan` into the job frame; V2 validates the plan, requires closed Inside climb walls, builds the wall region and runs `contour_v2_avoid` (still requiring earlier roughing passes to prove the walls cleared). Open sketch chains, outside sketch chains and conventional sketch chains are refused by name. |
| Boundary settings (Containment, Offset, CornerStyle, Extension, Include, Exclude) | planned | `v2::contour` sets `contour_side(true)` and runs `apply_area_controls` on the wall region before `contour_v2_avoid`. The finish stage then proves the controlled walls against the earlier roughing passes. |
| Limit boundary | planned when closed; refused when a ring opens | `contour_limit::confine` runs after `apply_area_controls`. If every kept ring stays closed, V2 plans it. If the Limit cuts any ring open into runs, V2 refuses by name as open chains. |
| Open boundary | refused: "does not plan an open boundary yet: an open boundary rides an open chain, and the kernel finish stage plans closed walls only" | An open boundary replaces the area with an open pass (`contour_open`). No kernel finish stage proves open chains yet. |
| 'Do not touch' items | planned (full-tool 3D proof, or refused by item name) | `contour_v2_links` subtracts the per-level `AvoidSpec::keepout_region` from the cleared region so keep-down links lift when a protected item blocks them. `contour_v2_avoid::finalize` elevates rapid links over protected items (`elevate_rapid_links`) and runs independent 3D full-tool verification (`hits_named` across flutes, shank and holder). If any hit remains (for example a protected item that intrudes into a closed lap), V2 refuses by item name rather than trimming the lap into an unproved open arc. |
| Whole model or stock source | refused: "plans picked closed walls or closed inside DXF sketch walls only, not a whole model or the stock: a whole model or stock source cuts its outer wall on the outside" | Every whole model or stock section has an outer perimeter loop that must be cut on the outside (`MaterialSide::Outside`). `pathkernel::recipe_contour` currently refuses `MaterialSide::Outside` (`RECIPE_CONTOUR_OUTSIDE`; outside contour is #7775), and whole-model contouring also needs per-Z-band multi-body slicing and stock-start handling. Dropping the outer loop would silently drop part of the model; cutting it on the inside would gouge the part. |
| Open chains (picked open runs, open sketch chains) | refused: "does not plan open chains yet: the kernel finish stage plans closed walls only" | `pathkernel::region` refuses open chains (`OPEN_NEEDS_SIDE`), and `pathkernel::finish` requires a `KernelRegion::Planar` cutter-centre area (`FINISH_NOT_PLANAR`) and plans closed laps with proved cleared-material leads. Planning open chains as unproved moves outside the kernel would break the Prime Directive. |

**Dropped.**

- Passing `AvoidSpec::surface_keepout_region` alone into `Bounds::keep_out`: that
  only offsets by the flute radius and misses wider shanks, holders and overhead
  protected geometry. Using `AvoidSpec::keepout_region` for keep-down links plus
  `elevate_rapid_links` and `hits_named` verifies the full 3D tool assembly.
- Trimming a closed V2 lap into open arcs around an intruding 'Do not touch'
  item: the kernel finish stage does not prove open laps yet.
- Slicing only internal holes of a whole-model source: silently dropping the
  outer perimeter would violate the Prime Directive.

**Laws.**

- `machining2d::contour_v2::avoid_tests::do_not_touch_clears_distant_item_and_refuses_blocking_item_by_name`:
  distant protected item plans cleanly; intruding item refuses by item name.
- `machining2d::contour_v2::avoid_tests::keep_down_link_across_protected_pin_lifts_to_retract_plane`:
  keep-down link across a protected pin lifts to the retract plane.
- `machining2d::contour_v2::avoid_tests::rapid_link_over_tall_protected_pin_elevates_above_clearance`:
  rapid link across a tall protected pin elevates above its clearance height.
- `app::operation::generate::v2::contour::tests::each_app_option_that_v2_does_not_honour_is_refused_by_name`:
  refusal table for remaining unhonoured app options.
- `view_prefs::planner_compare::sources::v2_contour_plans_closed_inside_dxf_sketch_and_refuses_open_or_outside`:
  roughed closed inside DXF sketch plans on V1 and V2 with zero gouge cells;
  outside and open sketch chains are refused by name on V2.
- `view_prefs::planner_compare::sources::v2_contour_refuses_nested_closed_dxf_sketch_chains`:
  concentric closed inside DXF sketch chains (R15 and R5) are refused by name on V2.
- `view_prefs::planner_compare::sources::v2_contour_plans_boundary_offset_and_refuses_open_boundary`:
  Boundary offset and enclosing Limit plan cleanly on V2 with zero gouge cells;
  open boundary is refused by name on V2.
- `view_prefs::planner_compare::sources::v2_contour_limit_boundary_excludes_ring_outside_limit`:
  Limit boundary enclosing one of two selected rings excludes the outside ring on V2.
- `view_prefs::planner_compare::sources::v2_contour_plans_clear_do_not_touch_and_refuses_blocking_item`:
  clear 'Do not touch' face plans with zero `live_avoid_problems` and zero gouge
  cells; blocking pocket wall refuses by name on V2.
- `view_prefs::planner_compare::sources::whole_model_stock_and_open_chain_sources_plan_on_v1_and_refuse_on_v2`:
  whole model and stock sources plan on V1 and refuse by name on V2.

**Not covered.** Outside contours (#7775), whole-model multi-band slicing
(waits on #7775), open-chain kernel finish stage, and trimming a closed lap into
open pieces around an intruding 'Do not touch' item.

**Cost to change later.** Low: whole-model and open-chain arms sit behind one
branch each in `generate/v2/contour.rs`, and `contour_v2_avoid.rs` is isolated
from the recipe call.
