## #5960 - The fixture profile vertex editors on the SolidCraft kit Grid (seventh PR)

**What was decided.** The vertex tables of the fixture profile editors
draw through the SolidCraft kit's editable `Grid` with a `GridSource`
(`fixture_points_grid.rs`): the spun half-profile (z, r, bulge) and the
extruded closed profile (u, v, bulge), in "Add profile / DXF fixture..."
and in the row of a placed profile fixture. The old `egui::Grid` with
`DragValue` inputs is deleted. Chosen as the next slice because it reuses
the glue of #6274 and #6284 (the tool shape points): the same three-number
vertex, one apply command (`InsertProfileFixture`, `SetFixtureProfile`), and
a geometry check in the command. The glue is generic over the vertex
(`Vertex` trait for `SpunPoint` and `ProfilePoint`), so one module serves
all four tables. Stacked on #6284 (it reuses `parse` and `shown` of
`tool_points_grid.rs`; only their visibility changed).

**Behaviour.**
- A row is one vertex: # (read-only), two length cells (Z, R or U, V) in
  the unit in use, a Bulge cell (a plain number) and a kit bin button.
  Cells are edited on a click. "Add point" stays the plain button under the
  table, with main's rule (a new vertex 10 along the first axis).
- The bin is greyed when the profile has its least number of vertices
  (2 spun, 3 extruded), as the old "Remove" button was.
- One grid gesture (a commit, a paste, a fill) lands whole or not at all.
  Text that is not a finite number is refused by the cell's name, for
  example `Point 2 z: "abc" is not a length in mm` or `Point 3 bulge must
  be a finite number, not 1e309`. The reason shows in red over the grid,
  in the same form as #6274 and #6284, until the next accepted edit, an
  Escape or a bin press.
- Range: main's inputs took any finite number (`UNBOUNDED`, also the plain
  bulge field). The grid takes the same; no range is looser or tighter.
  `f64::MAX` and `f64::MIN` are accepted; `1e309`, `-1e309`, `inf` and
  `NaN` are refused (pinned).
- A commit of the text that a cell shows keeps the exact value (3 or 4
  decimals in the cell, 4 for a bulge).
- Insert and Apply profile take a value still being typed, as Enter
  would. When that text, or a refusal not yet put right, is no number,
  the command is not made: the dialog or row shows `profile not inserted:
  ...` or `profile not changed: ...` with the cell's name.
- A degenerate profile typed in the cells is still refused: the commands
  call `FixtureProfile::mesh` (via `check`) as before, and fixture
  geometry feeds the collision checks. A test types a collapsed profile
  and checks that nothing is inserted.
- A draft replaced outside the grid (DXF load, kind switch, Reset, derive,
  undo) drops the grid's open edit and its refusal: the glue keeps the
  draft each grid last drew and compares it each frame and at Insert or
  Apply (as in #6284).
- The glue's only cache is one registry (`Entry`: last draft and refusal)
  under one key. A grid that was not drawn in the last frame (a closed
  dialog, a row that is gone) is dropped at the next draw, with its kit
  state, and a grid that missed a frame starts clean. So the registry holds
  the grids on screen only and a dialog that opens again starts without an
  old edit or reason. `registry_len` pins it.
- Per frame: the glue compares the draft in place against the bits that
  it kept (no list is built; the kept list is rewritten only when the
  draft changed), the unit note is a constant text, and the id text of a
  profile row is built once and kept while the row is drawn (it drops with
  the grids). Two pins count the rewrites and the id builds over 30 idle
  frames (0) and after one edit (1). The kit's `GridSource` returns its
  columns and cell texts as owned values each frame; that stays as in the
  other kit tables.

**AccessKit names.** A cell is named by the kit: "{column}, Point k", for
example "R, Point 2". Before, the inputs were "profile-dlg-spun R 2". The
bin is "Remove point k" (before: "Remove").

**Deviations.**
- Rows use the kit compact density (28 pt); the dialog's vertex area
  scrolls at 260 pt (it was 180 pt; the taller kit rows hid "Add point").
- A value is typed, not dragged: the kit number cell has no drag.
- The table fills the width it gets, up to 420 points.
- Not moved: the placement grid of the dialog (origin, yaw), the other
  fixture dialogs, the tool stack table and the cutting data rows.

**Dropped.** Memoising the profile check per frame: the editors never
called it per frame on main.
