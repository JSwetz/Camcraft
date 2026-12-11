## #2269 - Planar ladders and the solid-restart rule: pin, do not opt in

**What was decided.** The contour, slot and trace ladders do not opt into
`Motion::with_solid_restart()` (the pocket family's rule from #2265). One
test file, `crates/motion/tests/entry_links/ladder_solid_starts.rs`, pins
what each ladder does at a pass start after the first of its level when a
helix or a ramp is asked:

- Slot: one walk a level, so there is no pass link. A seated pre-drilled
  hole splits the walk, and the second pass starts on the column that the
  first pass has just cut (read with `plunge_law::column_cleared`).
- Trace: `TraceParams` has no entry field, so no helix or ramp can be
  asked. The test destructures every field, so a new entry field stops it
  compiling and makes its author answer this issue for the trace.
- Contour, plain rings: its own ring law (`contour_link::ring_entry`) gives
  each later ring the asked entry. On a tabbed level it dives, and an
  `entry:` note names the stand-in and the tab.

**Scope found after the first answer.** The answer for the contour is not
"no" for every path. Two contour paths can start in uncut stock with an
axial plunge and no `entry:` note: a later clipped piece of an avoid
contour (`contour_avoid_piece.rs`, `ring_link(..., false)`), and an outside
contour with an Arc entry whose keep-down link fails. They are filed as the
defect #6254 (P1). This PR does not fix them, so it refers to #2269 and
does not close it. #2269 closes when #6254 is fixed.

**Why.** The issue's done condition allows either an opt-in or a test that
the solid pass starts do not occur (or are named). The slot, the trace and
the plain contour rings showed no silent solid restart, so a code change
there would only move toolpaths and goldens without a safety gain. The two
contour paths of #6254 need a code change with its own pinning tests and
golden review, which is larger than this test-only PR.

**Dropped.** Opting each ladder in: the plain contour already has an
equivalent ring law, and the slot and trace have no case for the rule to
act on. Fixing #6254 in this PR: it is a P1 code change with its own
review tier, and this PR is test-only.

**Cost to change later.** Low. If a ladder gains a multi-pass level or an
entry parameter, the matching test fails and the opt-in is one call plus a
golden review.
