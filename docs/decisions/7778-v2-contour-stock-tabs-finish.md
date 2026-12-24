## #7778 - V2 2D Contour: stock to leave, floor stock, tabs and finish sequence

**Decided.** Under DEBUGGING V2 PATHS, 2D Contour now plans radial stock to
leave, floor stock, counted holding tabs and the radial finish sequence
(rough, finishing and spring bands). Stated tab positions stay refused by
name, consistent with other V2 picks (#7777).

| Option | V2 | Proof or reason |
|---|---|---|
| `stock_to_leave` | planned | `ContourRecipe` takes `wall_leave` and passes it to stage 1 (`region`) so the cutter-centre lap offsets by `r + wall_leave` in one step. The finish stage proves the remaining cut thickness (`cleared_leave - wall_leave`) against the earlier passes. An earlier pass that already cut nearer than `stock_to_leave` is refused by name. Control compensation programs the wall offset by `stock_to_leave` through `contour_comp::programmed_region`. |
| `floor_stock` | planned | `heights::resolve_params_with` already shifts `hl.bottom` by `floor_stock` and refuses non-finite or inverted bounds (`floor_stock::offset`). V2 uses `hl.bottom` directly, so the level ladder stops at `bottom + floor_stock`. |
| `tab_count`, `tab_width`, `tab_height` | planned | `contour_v2` uses `ContourParams::ring_levels()` so `tab_top = bottom_z + tab_height` is cut whole. Below `tab_top`, `contour_v2_tabs` fits `tab_count` evenly spaced bridges of at least `tab_width + D` (growing each window until the Euclidean bridge holds while keeping the kernel-proved seam leads outside every window), rides over each tab at `tab_top + TAB_RIDE_LIFT` along the cleared ring (or retracts when the tab is as tall as the cut), and holds the lap with a `tabs:` note if the windows fill the lap. |
| `picks.tabs` | refused: "does not plan stated tab positions yet: use the tab count" | Consistent with `picks.start` and `picks.exit` (#7777); no V2 stage places cuts at user picks yet. |
| `finish`, `finish_feed` | planned | `contour_v2_finish` schedules the rough, finishing and spring bands with `finish_schedule`, calls `contour_v2` for each band at its radial allowance and feed (`cp.feed` for rough, `finish_feed.unwrap_or(cp.feed)` for finish and spring), appends each finished band's moves as a `WallPass` at its allowance for the bands that follow, and joins bands at `clearance_z` (`append_band`). Plans round walls (inside and outside) and inside ellipses; outside ellipses/squares or inside squares may be refused by name at band 1 or 2 by the cleared-material bound. Refuses tabs and control/wear compensation by name, matching the old planner. |

**Dropped.**

- Offsetting `walls` by `-stock_to_leave` before `contour_recipe`: two sequential polygon offsets double arc-flattening error; passing `wall_leave` directly into `region` computes `-(r + wall_leave)` in one offset.
- Allowing a contour with `stock_to_leave` larger than an earlier pass's leave to cut air: the earlier pass already removed the requested allowance, so refusing by name is honest and matches the finish stage's lower leave bound.
- Splitting the seam into a tab window: keeping the seam outside every window preserves the kernel-proved `lead_in` and `lead_out` without unproved re-entry leads.

**Laws.**

- `pathkernel` law `contour_recipe_wall_leave_offsets_the_lap_and_refuses_bad_values`: `wall_leave` offsets the lap by `r + wall_leave`, and negative or non-finite values refuse with `BAD_FINISH_INPUT`.
- `machining2d::contour_v2::stock_tests`: radial stock to leave (including Control compensation and already-cut refusal), tabs (whole tab-top level, ride at `tab_top + TAB_RIDE_LIFT`, uncut bridges, held note when full), and finish sequence (rough, finish and spring bands, feeds, plunge count, tabs/compensation refusals).
- `view_prefs::planner_compare::stock`: end-to-end V1 vs V2 comparison laws with `simulate_document` reading remaining stock and asserting zero gouge cells for radial stock to leave, floor stock, holding tabs and the finish sequence.

**Cost to change later.** Low: tabs and finish sequence are isolated in
`contour_v2_tabs.rs` and `contour_v2_finish.rs`, and `wall_leave` is one field
on `ContourRecipe`.
