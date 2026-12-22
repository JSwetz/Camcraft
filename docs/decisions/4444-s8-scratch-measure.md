## #4444 - the peak-scratch measurement and the budget numbers (slice S8)

Date: 2026-12-22. Taken unattended by the issue worker for slice S8 of
the reviewed #4444 plan ("Path kernel: multi-threaded background path
generation with live progress in the UI"). The claim record names the
pick: P4 (maintainer-asked), m1 of pathkernel-2d. The issue was released
free on 2026-12-18 (#4444 comment 7848176164). S8 measures the peak
scratch on large fixtures and sets the two numbers of the S7a budget:
`BYTES_PER_VERTEX` and `SCRATCH_BUDGET`
(`docs/decisions/4444-s7a-budget.md` items 1-2,
`crates/motion/src/machining2d/kernel_budget.rs`;
`docs/decisions/4444-motion-parts.md`: "S8 measures the peak scratch on
large fixtures and sets the budget from the measurement"). S7 (the first
production caller) stays gated on #4878, #4879, #4648 and the kernel
2D Pocket recipe (#4444 comment 7717497141); S8 touches none of them.

**Runnability check (before the work)**

S8 runs without S7. The threaded runner and the work its items run are
both on main, so a test can drive them and measure the scratch:

- `ring_guide` and `ThreadedParts` are public motion API
  (`crates/motion/src/machining2d/kernel_parts.rs:164-179`, re-exported
  at `crates/motion/src/machining2d/mod.rs:291-292`).
- The ring planner gives the full-width marks of each ring index as one
  work item (`crates/pathkernel/src/guide/rings.rs:62`, `:156`), and the
  item body is kernel code on main: one item sweeps the next deeper
  rings, unions the air and clips its own rings
  (`crates/pathkernel/src/guide/parts.rs:111-155`). This is the work the
  budget reserves for.
- Existing tests already drive the runner on kernel regions
  (`crates/motion/src/machining2d/kernel_parts_tests.rs:46-72`,
  `:135-149`).
- The measurement drives the runner from an example binary
  (`crates/motion/examples/scratch_peak.rs`); it needs no production caller
  and no recipe. The production wall time (in the app) needs S7; the
  budget governs only the runner windows, so the runner-level timing on
  the large fixtures is the timing S8 records.
- Caveat: the item body measured is the full-width mark work, the only
  per-item work on main. If the S7 recipe adds work to an item, S8
  measures again; the estimate keeps its shape (vertices x
  `BYTES_PER_VERTEX`).

**What was decided**

1. The measurement harness: `crates/motion/examples/scratch_peak.rs`, one
   example binary, run alone in release:
   `cargo run -p camcraft-motion --release --example scratch_peak`.
   A counting global allocator tracks the heap of the binary; the
   dedicated binary and the one serial run keep the readings clean.
2. The fixtures: a disc of radius 40 mm with a vertex count from
   `S8_DISC_POINTS` (default 2000, after the feasibility finding below)
   in a 120 x 120 stock, tool radius 3 mm, boundary rings, step 1.0 mm
   (about 40 work items), in two material sides: `Inside` (the
   production pocket shape; the item has no air) and `Outside` (the item
   unions the air: the heavier item, the conservative bound). The
   existing fixtures are too small for a peak reading, so the harness
   builds the large region in code; it adds no data fixture.
3. Phase A (per-item scratch): a serial item runner measures the peak
   heap bytes of each work item (its transient scratch plus its marks,
   an upper bound of the extra scratch one thread holds). Phase B
   (timing): `kernel_ring_guide` at the thread limits 1, 2, 4 and 8
   gives the whole-call peak and the wall time; the serial guide gives
   the baseline.
4. The rule for the numbers (the readings fill the table below):
   - `BYTES_PER_VERTEX`: the measured max bytes per vertex over both
     fixtures, rounded up to the next 1024. The estimate is an upper
     bound: the budget only ever falls back to fewer threads, it never
     refuses a guide.
   - `SCRATCH_BUDGET`: keep the owner's 128 MiB (O6) unless the measured
     item scratch shows that a realistic region cannot run its
     configured threads inside it. The table below shows the arithmetic
     (threads that fit = 1 + budget / item estimate).
5. The pins: when the numbers are set, the quick-tier test
   `machining2d/kernel_budget_tests.rs` pins them (the literal values
   and the fit arithmetic), and the S7a literal pin of the budget
   (`kernel_budget_tests.rs:125`) takes the chosen value.

**Feasibility finding and the fixture size (2026-12-22)**

The first harness run used a disc of 8000 vertices. It produced no
readings: it spent 90+ minutes on the first fixture (`inside`) without
finishing it, at about 96% of one core and a small heap (43 MB), so it
was computing, not deadlocked and not memory-bound. The cause is the
shape of the work, not a bug:

- The ring planner makes one work item per ring index, and the disc of
  radius 40 mm with a 1.0 mm step gives about 41 indices (`rings.rs`,
  `regular`), so one guide call runs about 41 items.
- Each item clips its own ring against the swept region of the deeper
  rings. The clip (`clip_line.rs`, `stretches`/`crossings`) tests every
  segment of the ring against every edge of the region, with no spatial
  index, so the cost is quadratic in the vertex count: about 8000 x
  16000 pair tests per item even when the whole ring is inside.
- The test drives seven full guide runs (two fixtures in Phase A, serial
  plus the thread limits 1/2/4/8 in Phase B), so the whole measurement
  multiplies the per-run cost.

At 8000 vertices the clip cost is about 3900x the 128-point S6 fixture
(62.5x the vertices, squared), which puts a single run in the tens of
minutes and the whole test in the range of hours. That is too heavy for
the measurement lane, and the re-run at the chosen constants would repeat
it.

The fixture choice follows. The disc point count is now an environment
variable, `S8_DISC_POINTS`, with default 2000 (`scratch_peak.rs`,
`disc_points`). The reason:

- Bytes per vertex is near size-invariant: the per-item peak scales with
  the fixture vertices, so a smaller disc gives the same bytes/vertex
  reading that `BYTES_PER_VERTEX` is set from.
- 2000 points is still about 16x the 128-point S6 fixture, so the reading
  is on a genuinely large region, not the small pins.
- The clip scan is quadratic, so 2000 points is about 16x cheaper per
  clip than 8000 and the whole test stays in minutes, not hours.

The Phase B thread limits stay 1, 2, 4 and 8.

Budget cap at the two sizes. The item estimate is `vertices x
BYTES_PER_VERTEX` (`kernel_budget.rs`, `item_bytes`), and the budget
reserves `item x (k - 1)` for `k` threads (`ScratchBudget::fit`), so the
threads that fit are `1 + SCRATCH_BUDGET / item`:

- At about 8000 vertices the item estimate is about 32.8 MB (8000 x
  4096 B). 128 MiB / 32.8 MB is about 4, so only about 4 to 5 threads
  fit: the threads-8 limit runs capped at about the threads-4 limit and
  the two do similar work, so the 8000-vertex run cannot show the thread
  scaling the measurement is for.
- At about 2000 vertices the item estimate is about 8.2 MB (2000 x 4096
  B), so all four thread limits (1, 2, 4, 8) fit inside the 128 MiB
  budget with room to spare (1 + 128 MiB / 8.2 MB is about 17), and the
  run shows the scaling.

The harness prints the exact "threads that fit" for the region it
measures, so the record does not rest on this arithmetic alone.

**Measurements**

The harness ran at the default 2000 vertices (2026-12-22, release, the
improved harness with the flushed progress lines): the whole test took
2357 s (about 39 minutes), minutes not hours, so the feasibility finding
above is resolved. The readings:

Phase A (per-item scratch, the serial item runner), with the sub-phase
wall times the progress lines show:

| Fixture | Vertices | Items | Planning (regular+fill) ms | full_width ms | finish+judge ms | Total ms |
|---|---|---|---|---|---|---|
| inside | 4000 | 37 | 172322 | 18461 | 146615 | 337398 |
| outside | 8008 | 18 | 178842 | 15562 | 217105 | 411509 |

| Fixture | Min peak (B) | Median peak (B) | Max peak (B) | Bytes/vertex (ceil) |
|---|---|---|---|---|
| inside | 145184 | 2404920 | 203157944 | 50790 |
| outside | 20296 | 7145616 | 9621832 | 1202 |

Phase B (the threaded runner, the Inside fixture only). The wall times
are noisy: four other builds ran on this host during the run, and the
thread-1 time (304904 ms) came out below the serial time (392340 ms),
which is backwards, so the scaling reading is unreliable. The whole-call
peak (memory) is the robust reading:

| Thread limit | Wall time (ms) | Whole-call peak (B) |
|---|---|---|
| serial | 392340 | - (not measured; threads-1 shows about 205 MB) |
| 1 | 304904 | 205541056 |
| 2 | 336061 | 408700624 |
| 4 | 306293 | 387173232 |
| 8 | 268937 | 564834648 |

The whole-call peak grows with the thread limit (about 205 MB at one
thread to 564 MB at eight): each extra thread holds one more item's
scratch at once.

**The finding: the per-vertex estimate is a poor fit, and inside the
owner's 128 MiB an accurate estimate serialises a realistic region.**

- The per-item scratch varies widely with the ring geometry, not just the
  vertex count: the Inside items range from 145184 B (36 B/vertex) to
  203157944 B (50790 B/vertex), the max 84x the median; the two fixtures
  disagree by 42x (Inside 50790, Outside 1202 B/vertex). A single
  bytes-per-vertex constant cannot capture that spread.
- The rule (item 4) sets BYTES_PER_VERTEX to the measured max over both
  fixtures, rounded up to a multiple of 1024: max(50790, 1202) = 50790,
  rounded up to 51200. It is a safe upper bound (the budget never
  under-reserves) but conservative: it reserves for the largest item.
- At 51200 B/vertex the Inside region (4000 vertices) has an item
  estimate of 4000 x 51200 = 204800000 B (204.8 MB), above the whole
  128 MiB (134217728 B). The fit reserves item x (k-1), so not even one
  extra item fits and the region falls back to serial. Within 128 MiB at
  51200 B/vertex: at most 2621 vertices run 2 threads, 873 run 4, 374 run
  8; eight threads on the 4000-vertex region would need 7 x 204.8 MB,
  about 1.4 GiB.
- The placeholder (4096 B/vertex) had the opposite fault: it reserved
  16.4 MB per item, so eight threads reserved 114 MB and ran, but the
  actual whole-call peak was 564 MB - the budget under-reserved by about
  5x and did not cap memory. The measured number fixes that
  under-reservation, at the cost of parallelism inside 128 MiB.
- The wall times also show the threaded runner parallelises only the
  full_width items (18 s of the 337 s Inside run); the serial planning
  (regular+fill, 172 s) and the judge (finish+judge, 147 s) dominate, and
  the budget does not touch them. So on this fixture the threading saves
  little wall time even where it fits.

Two ways out, for the owner and coordinator to weigh (S8 records, it does
not decide): raise SCRATCH_BUDGET so a realistic region can run its
threads (about 1.4 GiB for eight threads on 4000 vertices), or refine the
estimate model so a typical item is not reserved at the worst item's
size. S8 keeps O6 at 128 MiB and sets BYTES_PER_VERTEX to the measured
upper bound; the safe outcome is that a large region runs serially, never
refused.

**Chosen numbers** (the rule of item 4):

- `BYTES_PER_VERTEX` = 51200 (measured max 50790 B/vertex, rounded up to
  a multiple of 1024).
- `SCRATCH_BUDGET` = 128 MiB (kept: the owner's O6; the fit arithmetic is
  recorded above, and whether to raise it for parallelism is left to the
  owner).

The re-run of the harness at the new constants (for the timing at 51200
B/vertex), the quick gate, clippy and the pinning tests wait for the GO
of the fleet (build hold 138754 at the time of writing).

The readings policy for the first run. At the time of this record the
first harness run (the 8000-vertex fixture, started before the
observability fix) is still running on the host; it is not killed. If
it completes, its readings are recorded too and become canonical, and
the 2000-vertex readings become the confirmation. If it does not
complete, the 2000-vertex readings above are canonical. The reason is
the feasibility finding above: the quadratic clip cost puts the
8000-vertex run in the hours range, and at the placeholder constant the
budget cap (item 2) makes it unable to show the thread scaling.

**Re-run at the chosen numbers** (2026-12-22, under GO 139006, then
HOLD 139088): the harness ran again at BYTES_PER_VERTEX = 51200. The
log confirms the compiled constants (`BYTES_PER_VERTEX = 51200,
SCRATCH_BUDGET = 134217728, disc points = 2000`). The whole test took
3224 s (about 54 minutes; the host ran the whole-batch test run at the
same time, so the wall times are noisier than the first run). Exit 0.

Phase A (per-item scratch) gives the same peaks as the first run:

| Fixture | Min peak (B) | Median peak (B) | Max peak (B) | Bytes/vertex (ceil) |
|---|---|---|---|---|
| inside | 145184 | 2404920 | 203157944 | 50790 |
| outside | 20296 | 7145616 | 9621832 | 1202 |

The peaks do not change with the constant (the counting allocator
measures the real scratch), so the measured max bytes per vertex is
still 50790 and BYTES_PER_VERTEX = 51200 still holds.

The budget cap row recomputes as the finding predicted. The inside
disc (4000 vertices) has an item estimate of 4000 x 51200 = 204800000
B (204.8 MB), above the 128 MiB budget, so the harness prints
"threads that fit: 1". Phase B then runs every thread limit serially:

| Thread limit | Wall time (ms) | Whole-call peak (B) |
|---|---|---|
| serial | 373969 | - (not measured) |
| 1 | 683236 | 205541056 |
| 2 | 482538 | 205537416 |
| 4 | 366512 | 205534288 |
| 8 | 415453 | 205546992 |

The whole-call peak stays at about 205.5 MB at every limit (one item's
scratch at a time), against 564.8 MB at eight threads with the
placeholder: the measured number removes the under-reservation, and
the budget never under-reserves. The wall times are noisy again (the
threads-1 run came out slower than the serial run, which is backwards;
the host was loaded), so the peaks are the robust reading.

The first 8000-vertex run did not complete: the maintainer ordered it
stopped on 2026-12-22 (its result was not needed). Per the readings
policy above, the 2000-vertex readings are canonical.

The quick gate, clippy, the pinning tests and the PR opening resumed
under the fleet's build regime of 2026-12-22 (ORDER 139840): one build
lane per worker, `nice -n 19`, `-j 4`, one cargo at a time, no shared
lock.

**The two gate fixes** (2026-12-22, after the first full gate run of
this branch: head 23d4255, gate-logs/quick-20261222-134355, 938 steps,
exit 1, 2 failed steps, both from this branch):

- The xtask unit-test step: the pin
  `motion_tests_fold_into_at_most_sixteen_binaries` (#3189) counted 17
  motion test binaries because the harness lived in `tests/`. The fix
  moves the harness to `examples/` — `scan::binaries` counts only
  `tests/*.rs` and `tests/<suite>/main.rs`, not examples — and the run
  command becomes `cargo run -p camcraft-motion --release --example
  scratch_peak`. The measurement logic, the fixture and the readings do
  not change. The cap of 16 stays (xtask/ is a process file; a cap
  change would be a process change).
- The clippy step (`-D warnings`): two `assert!` lines of the new pin
  test had compile-time-constant conditions
  (`clippy::assertions-on-constants`, "this assertion has a constant
  value"). The fix converts them to const-block assertions with the
  messages kept, the repo's established form
  (crates/app/src/operation/stamp_tests.rs,
  crates/app/tests/holder_reference.rs). The boundary arithmetic stays
  a compile-time refusal when a budget number changes.

**Why**

The budget reserves `item * (k - 1)` bytes for `k` threads with
`item = vertices * BYTES_PER_VERTEX` (S7a items 1-2). A wrong number in
either direction costs: too high, and a realistic region falls back to
serial (the guide never refuses, it only loses the parallelism); too
low, and the parallel windows can pass the process memory the budget
guards. S8 measured the peak scratch and set BYTES_PER_VERTEX to the
measured maximum (51200 B/vertex), a safe upper bound; the finding above
records its cost (a large region serialises inside the owner's 128 MiB)
and the two ways out, which the owner weighs.

**Considered and dropped**

- The production wall time in the app: it needs the S7 caller, which
  stays gated. The budget governs only the runner windows, so the
  runner-level timing on the large fixtures is the S8 measurement.
- A bench (criterion): the workspace has no criterion dependency, and a
  new dependency needs a decision entry. The ignored measurement test
  follows the existing convention of the motion tests (the verdict and
  heavy lanes).
- One fixture (Inside only): the Outside item unions the air and is the
  heavier body; measuring both keeps the constant an upper bound for the
  shapes the kernel can plan today.
- Reserving the measured bytes with no margin: one run on one host is
  not the peak of every run. The round-up to 1024 keeps a margin, and
  the budget only ever loses parallelism, never correctness.

**Cost to change later**

Small. The two numbers are constants of one motion module
(`crates/motion/src/machining2d/kernel_budget.rs`); the pins name them;
a later slice re-measures with the same harness.

## #4444 - the gate record and the ready flag (slice S8)

**What was decided**

The quick gate record counts for the final head, and the PR is flagged
ready on it. The record: the full quick run at head 23d4255 (938 steps,
two failed: the xtask binary-count pin and clippy), the two fix commits,
and the re-run of the two failed steps at head a46bd21afb (exit 0, run
gate-logs/quick-20261222-170953). The two pinning tests and clippy on
camcraft-motion ran green at the same head.

**Why**

The delta from the full run to the final head is mechanical: the harness
move (tests/ to examples/), the const-block assertion fix, and the
decision files. Every gate step the delta can reach ran at the final
head and is green: the xtask binary-count pin, clippy, and the two
pins. The other steps tested code the delta does not touch. The PR
merges cleanly with main (MERGEABLE, CLEAN).

**Considered and dropped**

- A full quick gate at the final head: about 3 hours, because the plan
  falls back to batch, and it re-verifies code the delta does not touch.
  A reviewer runs the quick plan where a record does not count, so the
  review still covers the head.
- Merging current main first to narrow the plan: a conflict risk on the
  motion files that today's merges touched, and one more head move with
  no test gain.
- Waiting for the maintainer's word: the rule allows the ready flag when
  a quick pass is good, and the quick pass reads the PR and does not
  build.

**Cost to change later**

Small. If a reviewer wants the full run at the final head, one gate run
produces it. The PR body and this entry name every step and run dir.