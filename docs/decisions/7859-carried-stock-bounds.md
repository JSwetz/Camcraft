## #7859 - a FromPrevious setup reads the carried origin box, not its own unused block

**Decided (unattended, #7859):**
`setup_stock::effective_stock_aabb` returns the
carried origin stock box whenever `carried_origin_stock` resolves, and
the setup's own saved block only when no carry resolves. Previously the
own block was read first, so a `FromPrevious` setup that still held an
unused saved block (the audit fixture's Setup2, block Z -1..18 over the
carried Z -2..18) reported a bottom 1 mm off what the sim uses, and a
`BottomOfStock` height on that setup was 1 mm off. The pin is
`from_previous_setup_with_unused_saved_stock_reads_the_carried_origin_box`
in `crates/app/tests/setup_stock_source/carried_heights.rs`, beside the
#7267 audit test for the next hop (Setup3).

**Why:** The review of #7267 (mkinney,
https://github.com/NeoTech/Camcraft/pull/7267#discussion_r4969043953)
named the class one hop earlier than the audit BLOCKER it fixed: the
sim ignores a `FromPrevious` setup's own block, so the carried origin
box is the only box the heights and reports can stand on. The review
gave the fix shape: carry first when the setup resolves to
`FromPrevious` and the carry is `Some`; own block only when the carry
gives `None`.

**Dropped:** The review's literal form checks
`setup::effective(world, setup) == Some(FromPrevious)` before calling
`carried_origin_stock`. That check is dropped as redundant:
`carried_origin_stock` returns `None` unless the target setup uses
`FromPrevious` and the whole carry chain resolves (its own guard at the
top of the function), so "carry resolved" and "FromPrevious with a
resolved carry" are the same condition. The dropped form would repeat
the guard in two places. No behaviour differs between the two forms.
An `Own` setup never resolves a carry, so it reads its own block as
before; a refused carry falls back to the own block as before (the
existing OpSkew fail-closed pin still passes: no own block there).

**Cost of changing it later:** The order of the two boxes is
the whole decision. Reverting it re-opens the 1 mm height error for
every `FromPrevious` setup that keeps a saved block; the new pin goes
red with the revert, so the cost of a wrong reversal is one red test.

## #7859 review addendum - the counted review fixes (2026-12-21)

**Recorded (unattended, from the counted review of PR #8030, qsmits):**
the review found 1 BLOCKER, 2 SHOULD-FIX and 1 NIT on this PR.

- **BLOCKER (the 400-line law):** the PR grew `crates/app/tests/setup_stock_source.rs` from 398 to 437 lines. Fixed by the split the review named: the new pin and its helpers now live in `crates/app/tests/setup_stock_source/carried_heights.rs`, declared from the roots file with one `#[path]` module line. The roots file is back to 400 lines.
- **SHOULD-FIX (the stamp had no term for the resolved box):** the stock-sourced stamp term (`stamp_stock::write_stock_or_carried_source`) now mirrors `effective_stock_aabb`: a resolved carry digests the carried stock entity and setup transform, own block or not; the own block is digested only when no carry resolves. Ops that read the setup stock beside their source get one scoped salt term (`carried-heights-7859`, written in `stamp_source::write` for the population the reading moved) so a project saved before reads its caches Stale once. The salt stays off the stock-sourced source: the mirror already moves those bytes. New pin: `an_unused_own_block_edit_does_not_move_a_carried_stock_op` - editing the unused own block does not move the stamp, editing the carried stock does. Without the mirror the pin is red at its first freshness assertion.
- **SHOULD-FIX (callers that still read the own block):** `job.rs`, `first_traverse_live.rs` and `material.rs` keep reading the own block (`stock_world_aabb_for` / `named_material` first) for the first traverse, the rapid law and the source facets of a Stock-source op, while the heights read the carried box. The review's lighter option was taken: note it in the PR, do not align the callers here. The review found no silent post (the carried-stock post gate refuses the unsafe cases by name); the two readings can differ by a few mm on one operation.
- **NIT (the merge order with #7881):** #7881 changes the same files and the order of the two boxes. The merger sets the merge order; this PR takes no side of it.

**Decided (unattended):** the mirror plus the scoped salt is the stamp fix; the callers stay as they are, noted in the PR.

**Why:** a verdict judged against a stock the generator no longer reads is the staleness the stamp exists to prevent, so the term must digest the box the reading resolved. The scoped salt is the repo's own pattern for a one-time Stale (#5681 `thin-stock-air-5681`, #3452 `part-off-kerf-side-v1`); a global output-version bump would churn every cached toolpath in every saved project for a change that moves one class of heights. Aligning the callers is a behaviour change of the traverse and rapid law with no reproduction of a wrong output: the post gate already refuses the unsafe cases by name.

**Dropped:** the global generator output-version bump (too broad); aligning the callers in this PR (no repro, the gate holds); moving the salt into `write_setup_stock` (three non-stamp callers - the rest caches and the stock-state key - would churn their keys too).

**Cost to change later:** low. The mirror is one branch order in one stamp term; the salt is one `h.write`. Reverting both re-opens the one-time Stale gap for saved projects and re-reads the unused own block in the stock-sourced stamp.