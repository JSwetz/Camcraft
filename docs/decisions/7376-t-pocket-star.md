## #7376 - The T pocket's star cell is not refused; the morph spiral stops early

**Decided.**

- Which of the three steps it was: **none of them**. On control 2's
  geometry (T pocket in a 100 x 100 square, bar X-50..50 Y20..50, stem
  X-15..15 Y-50..20, tool-centre area = the pocket inset 4 for the D8,
  helix D6) `star_cell` returns `Some`. An earlier draft of this file
  took its row count and its fallback cause from a Python port of the
  ladder. The figures below are a run of this head's Rust code on that
  fixture. The port is only where the first draft looked.
- Step 1, `wide_enough(center, 0.5 * 2.8 * r = 5.6)` = **`Ok(true)`**.
  The pin asserts that verdict.
- Step 2, `Star::new` = **`Some`, four rows**. `corner_radius` is 2 mm,
  and the ladder is `rho_c * 1.6^k`. The rows that are kept are 2,
  3.2, 5.12 and 8.192 mm. `max_rho()` is 8.192 mm. `min_rho()` is 2 mm.
  Row 0's rays, which `shortest()` and `reach()` read, are 14.610 mm
  and 77.546 mm. The seed `preferred_seed` returns is
  (-0.000000, 31.010000), and the orbit radius is the helix, 3 mm.
  On the first row the least signed distance from that seed to a wall
  of the denoised opening is 7.010 mm, so the orbit disc (the test asks
  3.001 mm) fits.
- The fifth ladder radius, 13.1072 mm, is still **one loop**, and
  `radial` from the seed still returns a row. `Star::new` of that
  radius alone returns `None`. The same signed-distance test
  `disc_in_kernel` uses, on the denoised opening, gives 2.295 mm from
  the seed to the nearest wall. The pole test asks 0.001 mm and passes.
  The orbit test asks 3.001 mm and fails. The ladder stops there
  because the entry orbit is not in the kernel, not because the opening
  split. The sixth radius, 20.97152 mm, opens to no loop. That is a
  later radius. It is not what stops the four rows.
- Step 3, the closing filter `(c.min_rho() - rho_c).abs() < 1e-9`,
  **cannot refuse this star**. `min_rho()` is 2 mm, which is `rho_c`.
- So the reading in the issue - "`star_cell` returns `None`, then the
  plan goes to the growth rings" - does not reproduce. `plan(reach,
  center, spec)` with `reach = center.offset(r)` returns `refused:
  None`. It leaves `rest` 4187.813 mm² of a reach of 5079.276 mm²
  (82.4% uncut). `HSM_REST_MAX` is 2% of that reach. The 69 passes stay
  in X -14.6277..14.6486, Y 11.4767..40.7481, so they do not reach the
  bar ends or the stem floor. `first_crossing` of those passes is
  `None`. The plan's own notes are:

  - `adaptive: out of the helix bore at (-0.00, 31.01) no spiral step holds the load - the least overload was cut`
  - `adaptive: wall corners rounded at R2.00 to keep the load - up to 1.22 mm corner scallop (worst at (-11.00, -46.00)) left for the finishing pass`
  - `adaptive: 59 microlift returns (0.3 mm or more over the cleared floor, 745 mm) replace 0 mm of wall riding in cut; 0 over the retract plane, 54 rides on at the floor, 9 retract hops`
  - `adaptive: worst planned load 66.7% of D at (-1.93, 19.12) exceeds the 20.0% optimal load by 233%`

  Travel on that plan: cut 1728.130 mm, floor air 903.054 mm, lifted
  745.183 mm, 20971 moves, **9 hops**. `over_budget` checks out-of-cut
  travel first (903 + 745 = 1648 mm, under 1.5 times 1728 mm) and then
  the hops, so it returns `would reach 9 passes a level by retract hops
  (over 8)`. `adaptive_ordered` prints that sentence whenever the plan
  does not cross itself and `over_budget` returns one, and it prints
  the rest percentage only when the budget is clear. The hop sentence
  is the first refusal the fallback note can print. It is not why the
  stock is still there. The morph spiral stops early, and the rest is
  what `adaptive_ordered` would have named if the hop count had been
  inside the budget.

**Why.**

- The pin is `adaptive::tests::the_control_2_t_pocket_is_a_star_cell`.
  It builds this pocket, takes the seed from `preferred_seed`, and
  asserts `wide_enough` is `Ok(true)`, `star_cell` is `Some`,
  `min_rho == rho_c`, `max_rho` is the fourth ladder radius, and the
  fifth ladder radius is one loop but not a row. A ladder cut down to
  its first radius goes red on `max_rho`.
- The plan figures above are one run of that same fixture's `plan` on
  this head, in an unoptimized test build (about 115 s). That run is
  not left in the suite. The star pin is the test that stays.

**Dropped.**

- The fix. Nothing in `adaptive/star.rs` changed - no threshold, not
  `wide_enough`, not `NOISE`, not the row ladder, not the filter; the
  seed search is untouched as well. `HOP_BUDGET` (8), `NONCUT_PER_CUT`,
  `MOVE_BUDGET` and `HSM_REST_MAX` are untouched. The morph spiral was
  only run, not edited.
- Why: the maintainer's decision 4. The issue's own status (2026-12-16)
  and `docs/design/path-kernel-k0-rev3.md` (1.3) say #7376 "is not fixed
  in the old planner" and closes as "fixed by the core"; `ROADMAP.md`
  puts control 2 in #4895 milestone a. A change that made the T pass by
  moving a horizon - a wider `wide_enough`, a smaller star rule, a
  raised hop budget - would hide a real fallback, which that decision
  forbids.
- Also dropped: asserting the whole toolpath. Control 2's spiral (one
  continuous spiral, radial step at most 1.5972, 0 CW steps, the outer
  loops on the outline) is milestone a's output. This branch does not
  claim the old planner's morph meets it.

**Risk.**

- The star pin was run on this head (see the result comment on the
  pull request). It is not an analysis-only pin.
- Control 2 still fails: the plan still falls back to the Offset rings.
  The note still leads with the hop sentence, because the travel has 9
  hops. This file is the record that the sentence is not the cause of
  the uncut stock.
- Cost to change later: low. Deleting the pin is one hunk; nothing in
  the generator depends on it.
