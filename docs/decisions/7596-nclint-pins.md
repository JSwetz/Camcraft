## #7596 - nclint: one pin per check kind, and a linear continuation join

Review of #6899 (merged). Four mutations left the 46 tests of the crate green.

**1. One table row per check kind, in `crates/nclint/tests/nclint/checks.rs`.**
- Each of the 16 kinds of `Check` has a program that fires (with its lines) and one that does
  not. `cutter_comp` has its own test: a forbidden code while G41 is on (finding), the same
  code after G40 (none), and the setter block `G41 G01` (none from its own state).
  `modal.cancelled`, the inclusive word range bounds and the continuation join have a test each.
- Why a table in the integration suite: the rows run through `RuleSet::from_json` and `lint`,
  the public API, so a check that is removed or never reached turns its row red. The suite joins
  the existing `nclint` directory suite.

**2. The continuation join keeps the index of the last block that holds words.**
- What: `join_continuations` (`token.rs`) tests `starts_with(mark)` first and reads the last
  holding block by index. It no longer walks back over the empty and comment blocks for each
  line, which was quadratic in the number of such lines (80 000 blank lines: 10.8 s).
- Output: identical. The old rule (the nearest earlier block that holds words, a macro or `%`)
  is the index of that block; a `%` block still stands alone.
- Pin: `join_looked` counts the blocks the lookup uses (one per continuation line); the test
  uses 200 000 blank lines and a loose 30 s time bound as a second signal.

**3. The text of #6873 item 8 is corrected** (the PR changed `xtask/`; the gate lists include `nclint`).

Cost to change: low. No format, API or output change.
