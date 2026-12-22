## #7472 - A radial stepdown on Rotary Parallel (slice 2: the fields, the file, MCP and the generate arm)

**Decided.** Rotary Parallel gets `stepdown: Option<f64>` and
`max_passes: Option<u32>`, the same two fields, laws and words that #7510
gave Rotary Flow (#7470), each mirrored at its site:

- `OpParams::RotaryParallel` carries both, `None` by default (the seed).
- The store door (`is_sane`) takes a stepdown above 0, a cap of 1 or more,
  and a cap only with a stepdown. The command names the field: the shared
  `POSITIVE` and `AT_LEAST_ONE` keys, and `cap_problem` now reads
  Rotary Parallel beside Rotary Flow and Rotary Guided ("max_passes caps the stepdown's levels - set stepdown, or clear
  max_passes").
- The staleness digest writes the two values only when set
  (`rotary-parallel-stepdown`, `rotary-parallel-max-passes`), so every op
  without them keeps its hash.
- The project file: two additive keys, written only when set, no version
  step-up (the GapLink law, as #7470). A file without them opens and saves
  byte for byte; a bad value is refused at the loader by the same door.
  The conditional v104 step of #7882 (stated contour tab positions) is not
  ours: a stepdown alone leaves the file at the version it had, and a
  v104 file can hold both.
- MCP needs no code of its own: `add_operation` / `edit_operation` and
  `list_operation_types` read the DTO, so the keys and the refusals ride
  them as they do for Flow. Pinned by the Flow test, now run for both kinds.
- The Passes tab draws Flow's own rows (`rotary_page::stepdown_rows`)
  under Stock to leave. The hint's last sentence is the kind's own: what
  its ladder needs (`FLOW_NEEDS` keeps Flow's text byte for byte;
  Parallel's names the stock, a centre-cutting ball and no radial Top or
  Bottom, the three things its kernel refuses by name, and says that
  "Do not touch" items and a part that is no revolve are refused).
- The generate arm calls `rotary_parallel_ladder` with a
  `ParallelJob` when a stepdown is set (the choice lives in
  `operation/generate/rotary_parallel_arm.rs`, as Rotary Guided's arm does, so
  `generate.rs` does not grow), inside the same
  `guard_posed` closure, so the centre-cutting law and the letter gate
  are unchanged; with no stepdown it calls `main`'s own entries as
  before (`rotary_parallel_leave_avoiding` with the op's "Do not touch"
  items, or `rotary_parallel_wrap_leave` on a part that is no revolve,
  #7175). `ParallelJob` gained one field, `avoid` (the items).

**Interactions, each pinned or refused by name.**

- Stock to leave + stepdown: works; the last level stands the allowance
  off (pinned end to end).
- Picked faces + stepdown: works; each level keeps its cut over the
  picks (pinned end to end).
- A stated radial Top or Bottom, no stock, a tool that must ramp in, a
  cap too low for the stock: refused by the kernel's named messages,
  pinned through the arm.
- "Do not touch" + stepdown: refused by name (#7493 made the one pass
  keep clear of the items; the ladder does not read them). The ladder's
  `Plan::of` refuses any item before it plans: "Rotary Parallel: a
  stepdown is not read against "Do not touch" items (...) - clear them
  on this operation, or leave the stepdown empty: the one pass keeps
  clear of them". An empty list is no items. Pinned in the kernel
  (`rotary_parallel_stepdown_avoid`) and end to end
  (`do_not_touch_with_a_stepdown_is_refused_by_name_and_the_one_pass_keeps_it`).
  Proving the levels against the items (trim each level, read each link
  against them) is a follow-up, not this PR.
- Wrap passes (#7175, a part that is no revolve) + stepdown: refused by
  name in the arm, before any plan: the ladder's levels are proved over
  a solid of revolution only, and the wrap passes have no levels.
  Pinned: `rotary_parallel_non_round::leave::a_stepdown_on_the_wrap_passes_is_refused_by_name`.
- Pass leads: Rotary Parallel has none on `main`; nothing to read.
- The station read of the air (#7574, Rotary Flow): not read here. The
  ladder keeps #7470's read, the cylinder around the stock
  (`AirSpec::cylinder`), as Rotary Guided does: it can only feed more air,
  never skip a cut. Handing it the station read is a follow-up.
- i18n: #7510 added no catalogue keys for its rows; the rows here are the
  same strings, and the Parallel hint falls back to English as Flow's
  does.

**The shank, measured through the document** (d18 blank over the laid
bar's d10 neck, 4 mm of stock, d6 ball on a d6 shank, verify's own
strikes):

- 3.5 mm of flute, a blank that ends with the bar: one pass 125 shank
  strikes; 1 mm levels 0, and the program verifies clean (pinned).
- 2 mm of flute (below the ball's 3 mm equator, so the shank rides wider
  than the ball): one pass 181 strikes, 2.730 mm deep; 1 mm levels 64,
  1.833 mm deep, on the scallop ridges the levels above leave between
  passes, not on the blank's end faces (a full-length blank gives the
  same depth). Each blocks the post (pinned as fewer and shallower).
- A blank that runs past the part's end: the kind leaves the end stock
  (#2343), so 3.5 mm of flute still strikes it 6 times, 0.5 mm deep, in
  1 mm levels (143 in one pass). Verify blocks the post.

**Dropped.**

- A Parallel-only copy of the rows: the shared rows with a kind clause
  keep one law and one test.
- Silently clearing a radial Top/Bottom when a stepdown is set: the
  kernel refuses it by name, and the hint says so before Apply.
- Editing the slice-1 decision file: this file holds slice 2, so the
  stacked PR does not conflict with fixes on the slice-1 branch.

**Cost to change later.** If the in-process stock (#7511 / #7574) lands,
the arm passes it in `ParallelJob::stock`; no field changes.
