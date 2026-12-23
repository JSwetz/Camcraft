# 7918 - stale fig8 baselines

## #7918 - re-record the fig8 goldens after the arc-fit change of #7288

**What was decided.** The stale golden files of issue #7918 are re-recorded
from the current `main`, in one PR:

- the five x86_64 files of `offset_pass_start`
  (`crates/app/tests/golden/offset2d_fig8_*.cl`) and the five x86_64 files
  of `pocket_pass_start` (`crates/app/tests/golden/kernel_pocket2d_fig8_*.cl`),
  re-recorded with `WRITE_GOLDEN=1` on the local host once it was free
  (the order on #7918 moved the recording from the remote host that holds
  the release tag to the local one);
- the macOS arm64 pair files (`*.macos-arm64.cl`), recorded on the arm64
  host of the fleet, then found byte-equal to the x86_64 re-record in all
  four cases, and deleted with their `ARM64_CASES` entries by the rule of
  the pin test `fig8_pocket_arm64_goldens_hold_the_x86_64_toolpath` (an
  equal pair goes). `ARM64_CASES` is now empty; the mechanism stays in
  place, and `the_arch_pin_rejects_a_changed_toolpath` reads its source
  case (`waterline_auto`) directly.

**Why.** The release gate of v0.33.0 was red because the baselines predate
PR #7288 (fit 2D Pocket ring arcs on the cutter-centre side only; read the
ring arc side on each arc's run). #7288 changed the arc fit that both the
Pocket Waterline and the Offset2D routes share (`ring_fit` in
`crates/motion/src/machining2d/pocket_emit.rs`), so the recorded goldens
no longer matched the output of `main`. The new output is proved correct
and safe before it is recorded: every arc of the new output has a radius
inside the cutter range (0 unproved of 2124 checked), the files' own notes
report 0 arcs that could not be proved inside the cutter-centre area, and
the verifier diagnostics grew (ShankHit warnings 27 to 51 inside, 26 to 48
auto). The two re-records agree byte-for-byte on all five Pocket cases,
including the unpaired `waterline_inside` (git blobs of the two platforms
match), which proves the #5356 pairing has no user at the current `main`.
The full proof is the finding comment on #7918.

**What was considered and dropped.**

- Re-recording the goldens without the proof: dropped. A golden is only
  re-recorded after the cause (PR #7288) and the safety of the new output
  are proved; otherwise the result is a finding, not a re-record.
- Recording on the remote host that holds the release tag: superseded. The
  local host freed up (order on #7918), and the recording ran locally; the
  remote run never started.
- Keeping the arm64 pair files, zigzag included: dropped. The re-records
  of the two platforms are byte-equal in all four cases (git blobs match),
  and the pin test's own rule deletes an equal pair and its entry; keeping
  them leaves the test red.

**What it would cost to change later.** The re-record is data, not code. If
a later change moves the toolpath again, the same procedure repeats: prove
the cause, re-record on both platforms, keep `golden_arch` green. If a case
differs on macOS arm64 again, its pair file is recorded on that platform
and its name goes back into `ARM64_CASES`; the pin test then holds the two
files together.