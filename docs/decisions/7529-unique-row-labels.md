## #7529 - one label for each row of "Tool and cutting data"

**Decided.**

- The two suggestion read-outs of the cutting-data group are renamed, so
  that no two rows of the group carry one label:
  "Spindle" -> "Suggested spindle speed" and "Feed" -> "Suggested feed".
  The words are the issue's own ("its rows say what they are: 'Suggested
  feed', 'Suggested spindle speed'").
- The rows the user sets keep their names: the feed field stays "Feed" and
  the spindle field stays "Spindle speed". They are the values that are
  edited, so the shorter name is the correct one for them.
- The rename is the label argument of the two `prop_row` calls and nothing
  else: the numbers, the `->` form of the read-out, the roles of the three
  value kinds, the Apply button and its refusals are untouched. No command,
  no toolpath and no G-code changes.
- A row's label is also its row key (`kit_row::row_key`) and the name the
  seam gives the row's controls (#1119), so the rename re-keys those two
  rows' hints, their remembered height and their screen-reader names. That
  is why the pin below reads the drawn page rather than the source.
- Pinned by `every_row_label_in_tool_and_cutting_data_is_unique`
  (`crates/ui/src/egui_app/tests/row_labels_unique.rs`): with only the
  group open it collects the pane's label column and fails on any label
  that names two rows.

**Why.** The group drew "Feed" twice (the field at the top, the suggestion
read-out at the bottom) and "Spindle speed" beside "Spindle". A reader of the
pane cannot tell which row is the value and which is the suggestion, and a
screen reader reads one name for two rows.

**Dropped.** Renaming the set-value rows instead ("Cutting feed" /
"Spindle speed"): the issue names the suggestion rows, and a longer label on
the edited row costs width in every operation page without making it
clearer. Renaming the group's own "Suggested" row (its Vc/fz read-out):
that row is not one of the duplicates, and renaming it belongs to the
issue's second bullet (the suggestion becomes one block with a heading of
its own).

**Not in this slice.** The other bullets of #7529 - the three value roles
and their one look, the read-out that leaves the Tab order, the suggestion
block with its heading and its button, the one place for the unit, and the
inherited value that says so in words in the field. They need the read-out
row and the unit-in-field the SolidCraft kit does not have yet (#6159), and
each of them is its own slice.

**Cost to change.** Small: two label strings in `feeds_page.rs` and one
test. Anything that keys on the old labels (a hint, a search entry, a test)
would have to follow the rename; nothing does today.
