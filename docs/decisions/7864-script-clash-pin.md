# docs/decisions - issue 7864

## #7864 - the .camtools clash renumber is pinned on the script door, the skipped-tool finding is answered from main

**What was decided.** Issue #7864 carries the two open SHOULD-FIX
findings of the counted review of #7624. The skipped-tool finding
(`crates/app/src/commands/tool_import/mod.rs`, r4983718626: a skipped
tool gets no `NumberAssignment`, so the #7045 old-to-new list misses
it) needs no code here: main already carries the fix (the skip arm
pushes `report.number(&name, explicit_num, kept)`, `changed` computed
in `report::number`) and the pin
(`skipped_tool_reports_its_file_and_document_numbers` in
`crates/app/tests/tool_import_modes.rs`, which runs the review's own
probe: document T1, file T5, report `Alpha: T5 -> T1 (changed)`). It
landed with `9c46ba9e73` (#7045). The review's other finding
(`crates/app/src/tool_library.rs`, r4978553850: every `.camtools`
entry says `renumber_on_clash: true` and the per-entry flag wins over
the `false` the script and MCP door pass, so a clash renumbers instead
of refusing) is the intended behaviour; what was missing is the one
script-path test the review asked for. This branch adds it:
`script_import_of_a_colliding_camtools_file_renumbers_not_refuses` in
`crates/app/tests/scripting.rs` - `cam.load` a document holding T1,
`cam.importTools` a `.camtools` file whose tool wants T1, and the
import succeeds with the report naming `Alpha: T1 -> T2 (changed)`.
The behaviour change for script callers is stated in the issue answer
instead of the PR body.

**Why.** The direct-command route already has two clash pins
(`camtools_roundtrip_keeps_free_numbers_and_renumbers_collisions_with_report`
and `camtools_collision_does_not_take_a_later_tools_free_number`), but
both build the library in memory and call `ImportTools` directly; the
door a script or the MCP server actually uses (`cam.importTools` ->
`ImportTools::with_options`, which passes `renumber_on_clash=false`)
had no test of its own. The review's probe is the operator's real
path, so the pin belongs there.

**What was considered and dropped.** Editing the body of the merged
PR #7624 to state the loosening: dropped - it is another author's
merged PR, and the issue answer carries the statement on the record
where the follow-up lives. A product change to restore a strict
refusal for script callers: dropped - the review calls the loosening
intended, and the per-entry flag is how a `.camtools` file says its
numbers may move.

**What it would cost to change later.** If the strict refusal ever
comes back for the script door, this test is the one that turns red
first; the two direct-command pins stay green either way.