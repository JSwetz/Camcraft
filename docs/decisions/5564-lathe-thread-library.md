## #5564 - Lathe Threading thread library (ISO metric, UNC, UNF, UNEF)

**What was decided.**
- Place the standard screw-thread catalog and math in `camcraft-tools::thread_library` (split into `thread_library.rs`, `thread_library_math.rs`, `thread_library_metric.rs`, and `thread_library_unified.rs`) so both Lathe Threading (`#5564`) and future Thread Milling forms (`#987`) share one clean-room table.
- Derive diameter limits and thread depths purely from the published analytical formulas in ISO 68-1, ISO 724, ISO 965-1 (classes `6g` external and `6H` internal) and ASME B1.1 (classes `2A` external and `2B` internal), citing the standard on every row.
- Parameterize radial thread depth on the insert's included form angle (`H = P / (2 * tan(alpha / 2))`, external `17/24 * H`, internal `5/8 * H`) using the mounted threading insert's `tip_angle` (falling back to 60 deg), so `#893` partial-profile inserts plug into the same depth path.
- Store an optional `thread_spec: Option<ThreadSpec>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`) on `OpParams::Threading` recording the selected designation, external/internal side, and editable major/minor diameters. Selecting a thread populates `pitch`, `depth`, `major_diameter`, and `minor_diameter`, while leaving all four editable by the operator. When `thread_spec` is `None` (default), manual behavior, project serialization, and operation digests remain unchanged.
- Display and edit pitch in threads per inch (`Pitch (TPI)`) in the UI whenever a Unified (`UNC`, `UNF`, `UNEF`) thread is selected, converting `pitch_mm = 25.4 / tpi`.

**Why.**
- Analytical ISO 965-1 and ASME B1.1 formulas guarantee a clean-room implementation directly traceable to public standards, without transcribing any third-party CAM table, while matching published limits to within standard rounding.
- Storing `pitch` and `depth` directly on `OpParams::Threading` (populated on selection rather than re-derived on generate) lets operators override any value after choosing a library thread and keeps existing post/kernel paths unchanged.

**Considered and dropped.**
- Storing only a thread name and recomputing pitch/depth during generation: dropped because the operator must be able to edit pitch, diameters, and depth after selection.
- Hardcoding 60-degree depth constants only: dropped so non-60-degree inserts and `#893` partial-profile inserts can feed their form angle directly.

**Cost to change later.**
- Low. Additional thread series (e.g. Whitworth, BSP, NPT, trapezoidal for `#987`) can be added as new `ThreadSeries` variants and sibling table modules in `camcraft-tools::thread_library`, and partial-profile tip truncation (`#893`) can extend `math::thread_depth_mm`.
