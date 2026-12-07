## #5566 - Lathe Threading with a Groove tool (oil grooves)

- **What was decided**:
  1. Added `ToolKind::Groove` to `tool_law::THREAD_INSERT` (after `ToolKind::Thread`, with `fitting_tools` ordering `Groove` before `Thread` so quick-add still prefers a threading insert when one exists).
  2. Added `ThreadToolForm` (`VInsert { form_angle }` | `GrooveBlade { corner_r }`) to `camcraft_motion::turning::thread` and `Floor::BladeCorner` to `revolve::Floor` so generation and meridian verification use the groove blade's real width and corner form rather than a 60-degree V.
  3. Emitted one non-blocking advisory warning `Warning::GrooveThreadPattern { at }` (`blocks_post() == false`, displaying `"a Groove tool runs a thread pattern"`) whenever `OpParams::Threading` runs with `ToolKind::Groove`.
  4. Restricted Groove-tool Threading to `InfeedMethod::Radial` (refusing `Flank`/`Alternating` infeed early in `infeed_plan_gate` and in the kernel), because a grooving blade has vertical flanks (0-degree half-angle) and axial flank shifting would gouge the groove wall.
  5. Kept `posting_nose::is_blade_cut` returning `false` for `OpParams::Threading`, so helical oil grooves post on the blade centerline through the existing `G32`/`G76` thread path without tripping `control_point_path`'s meridian-only guard.
- **Why**:
  - A dedicated `Warning` variant surfaces the advisory warning uniformly across CLI, MCP (`blocks_post: false`), UI (`Word::Review`), and the issues card without blocking posting, while keeping all gouge, rapid, and holder collision checks blocking.
  - Representing the blade form via `ThreadToolForm` preserves existing `ThreadParams` and `thread_warnings` signatures and V-form invariants unchanged.
- **What was considered and dropped**:
  - *Storing the warning only in `path.notes`*: dropped because `path.notes` are not counted as operation warnings in `OperationState::warnings` or MCP `findings`.
  - *Overloading `form_angle = 0.0` in `ThreadParams`*: dropped because existing V-form tests assert that `form_angle = 0.0` is refused/flagged as invalid for V-form inserts.
- **Cost to change later**: Low. `ThreadToolForm` is an internal turning-kernel enum; adding blade-corner Z touch-off shifts for `ThreadCycle` later would only extend `posting_nose` and `control_point_path` for `t.threads`.
