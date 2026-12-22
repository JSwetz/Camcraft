## #8075 - The lean across the feed is "Side tilt angle", not "Tool lag angle"

**Decided.**

1. On each multi-axis kind whose `lag_deg` turns the tool about the feed
   tangent (`camcraft_motion::multiaxis::tilt::command_axis`), the row is
   **Side tilt angle**. Its hint says that a positive value leans the
   spindle end to the right of the feed direction, seen from the spindle.
   That is the sign of `command_axis` (pinned by
   `tilt::tests::lag_leans_sideways_against_the_feed`: feed +X, normal +Z,
   a positive value tips the axis toward -Y).
2. The **Tool lead angle** hint says that a negative lead leans the tool
   back, trailing the cut. This is the common meaning of "lag".
3. The refusal and note texts that named the sideways lean "lag" now say
   "side tilt": Rotary Flow (the lean or shift refusal, the one-rotary
   refusals, the Do not touch refusal), Rotary Guided and Rotary Contour
   on a part that is not a shape of revolution.
4. **Multi-Axis Deburr keeps "Tool lag angle".** There `lag_deg` is a true
   lag: both leans are along the travel, each 0 or more, and the ride
   takes `lead - lag` (`deburr_axis`, `deburr_pose::Lean`). Its page used
   the shared trio, whose hint said "lean across the feed (side tilt)".
   That hint was wrong for this kind. The page now has its own trio
   (`pose_rows::deburr_axis_editor`) whose hint says "lean back along the
   travel ... Not a side tilt".
5. The stored field stays `lag_deg` in the project file and in MCP. No
   serde attribute changes, so a project saved before this change opens
   with the same values, and the same numbers give the same program.
6. The pose rows move from `kind_editors.rs` (446 lines on main, past the
   line law) to their own file `pose_rows.rs`, a child module of
   `kind_editors` (`#[path]`), so `egui_app/mod.rs` does not grow.
   `kind_editors` re-exports `axis_editor` and `rotary_axis_editor`, so
   the pages that call them do not change. The new UI tests ride
   `tests/rotary_flow_lean_page.rs` the same way, so `tests.rs` does not
   grow.

**Why.** In common machining use "lead" and "lag" are the two senses of
one lean along the feed. A machinist reads "lag 5" as "lean back 5" and
gets a sideways lean, which a one-rotary machine then refuses with a
message about a "lag".

**Dropped.**

- An MCP alias `side_tilt_deg` (the issue says "may"). The MCP edit path
  merges the request into the stored params; an alias key beside
  `lag_deg` needs its own merge rule and its own tests. It can come in a
  separate change without a change to the stored file.
- Renaming the Rust field `lag_deg`: it is the project-file and MCP key.

**Cost to change later.** Text only: the labels are constants in
`pose_rows.rs`, and the guide and the UI tests name them.
