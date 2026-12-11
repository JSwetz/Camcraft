## #5962 - The form seam's rows on the SolidCraft kit row (slice 1)

**Decided.** `prop_row`, `prop_row_wide`, `prop_row_hint`, `text_row`,
`check_row` (and `check_row_with`) draw each row through the kit's row
(`solidcraft_ui_kit::sized_row`, with `settings_form` for the label column
and `with_row_label_tooltip` for the help). The kit paints the label, its
hover text and the row height (`control_height`, 28 pt). Every public
signature stays, so the page files do not change. Two exceptions: the two
callers of the removed `row_label_id` (`tool_catalog_rows.rs`,
`tool_body_assembly_page.rs`) now call `name_by_row`.

1. **Label width.** The label column is half the row, at least 1.6 x the
   kit's `form_label_width` token (the kit's widest label column), and never
   so wide that a compact control (`CTRL_W`) loses its room. The gutter is
   the kit's `space_14`. `LABEL_W` (120 pt) is deleted. `consequence` lines
   up with the control column, and `prop_grid` uses the same floor.
2. **Names.** A control in a kit row has ONE accessible name: the
   `labelled_by` relation to the label node that the kit draws, as the
   seam's rows named their controls before (#1119). The kit's own
   controls take a copy of the row's text from the kit row's tag, and
   `name_by_row` gives that copy to native egui controls. When the row is
   drawn, and only while AccessKit is on, the row clears that copy and
   links the control to the label node (`link_names` in
   `layout/kit_row.rs`). So a screen reader reads one name, and a test
   query by the name finds the control, not also its label. A page's own
   `named_by` row (a `Grid` row) keeps `labelled_by` as before. Pinned by
   `layout::kit_row::tests::a_row_names_its_kit_and_native_controls_once`
   and the unchanged
   `form_seam_controls_preserve_labels_clicks_and_accessible_names`.
3. **`hint` after a row.** The kit sets a row label's hover text only
   before the row draws. A `hint` that a page gives after its row is kept
   for that row (key: its ui, its label and the count of earlier rows of
   that label in the ui this pass, so two rows with one label keep their
   own hints, and a widget added above keeps the key) and shows from the
   next frame
   on. A row with its own help (`prop_row_hint`) or several hints after it
   shows them all as one text, as the label showed all its tooltips
   before. The joined text is made again only when one of the texts
   changes. The memory holds
   only rows with a hint or a tall control, and it
   forgets a row that was not drawn in the last frame (pinned by a len
   test).
4. **Tall controls.** The kit row clips its controls to its height. A row
   whose controls need more (the tool's notes field) keeps the height it
   needed from the next frame on, so nothing stays cut. It does not discard
   the pass: a discarded pass gives the frame's clicks to the controls a
   second time. A control that fills the height it gets grows at most two
   times. The row centres its controls in its whole height, so its measure
   never drops under that height: a tall row keeps its height while it
   stays on screen, and goes back to the kit's height after it leaves the
   screen for a frame.
5. **Control order.** The controls stay right to left in the control
   column, as before. Multi-control rows keep their order and keyboard
   order. The fields fill the column in slice 2 (the field seam).
6. **Hover text cost.** The kit's `with_row_label_tooltip` copies the text
   each time it gets one. A row hands it the text only while the pointer
   is on the row or while AccessKit reads the tree (the label's
   description). Still frames with no pointer copy nothing (call-count
   pin). The pointer test needs the row's rect before it draws, which only
   a top-down ui gives (every seam page); in any other layout the row hands
   the text every frame. An empty hint or help keeps no entry and opens no tooltip.

**Why.** Owner decision of 6 Dec 2026 on #5962: conform to SolidCraft in
all cases, no local look-alike. The kit's own label column (70 to 112 pt,
by the widest label of a kit form scope) cuts most CAM labels, and the
pages are not inside a kit form scope. Half the row with the kit's widest
column as the floor keeps the labels readable and the rows aligned. One
name per control keeps what a screen reader read before.

**Dropped.** The kit's per-form label column (labels cut, and the rows of
one page would not line up without a page-wide scope). A fixed 112 pt
column (cuts long labels on a wide pane, which
`property_label_uses_spare_panel_width` forbids). The kit's copy of the
row's text as the control's only name: the label node and the control then
both answer to the name, and about 75 test queries by name found two nodes.
Keeping the copy next to `labelled_by` (two name sources). A hidden label
node for `row_label_id` (a second Label node with the same text breaks role
queries). Clipping a tall control (it hides a field).

**Cost to change.** Small. The label rule is one function
(`layout::kit_row::label_width`). The naming rule is `link_names` and
`name_by_row`. If the kit gets a post-draw label tooltip, an auto-height
row or a label relation of its own, the row memory and `link_names` go
away. The 28 pt kit row makes pages taller than the old 18 pt rows. The fit
rule (actions reachable at 1280x720) holds through the page scroll. Two
test harnesses that must show a whole page or the whole Tool tab without a
scroll grow from 1400 and 1600 to 2400 points high (`dialog_tests::page`,
`tool_library_assembly::tall_window`).
