## #7936 - A law on a real pocket holds the guard of HAIRPIN_UNCUT

**What was decided.** The law
`hairpin_refuses_a_cut_that_leaves_too_much_of_its_front_uncut_and_takes_the_next_turn_back`
(`crates/pathkernel/tests/laws/hairpin_refusals.rs`) holds the guard with a real
input: a round pocket R40 with a round pin R3, S at (20, 0), first front 13.1,
step 1.6. The guard and its limit (13.2 mm at the step 1.6) do not change.

| Front (branch 1) | Uncut with the guard | Uncut without the guard |
|---|---|---|
| 11 | 13.08 mm, turn-back 4.0 | 13.28 mm |
| 12 | 13.10 mm, turn-back 4.0 | 14.60 mm |

**Why the law does not read the name of the refusal.** The guard refuses one try
of a stroke. The stage then tries the next turn-back, and after a biarc landing
it tries the start of the branch. A scan did not find a pocket for which
`HAIRPIN_UNCUT` is the result of the plan:

- 3118 inputs: round, square, diamond, slot and L pockets, with round and square
  pins, bars and peninsulas, first front 8 to 24, steps 0.8, 1.6, 2.4 and 3.2.
- In 1136 of them the guard refuses a try. Each of these tries starts at a
  biarc landing.
- A try from the start of the branch leaves at most 0.75 of the limit uncut.

This is a scan and not a proof. The unit test in
`crates/pathkernel/src/hairpin/fit.rs` forces the name by data (a start 14 mm
into a front); it stays.

**What held the guard before.** On main c23045ac84 (it has #8011) only the unit
test: the hairpin cover laws stay green without the guard, and with the limit
times 1000. On the older main f99ad61ea3 two cover laws were red by accident:
`hairpin_cover_a_move_is_inside_the_clearing_region_between_two_checks_too`
without the guard, and also
`hairpin_cover_each_stroke_leaves_at_most_the_limit_of_its_front_uncut` with the
limit times 1000. No law named an input for this guard.

**Considered and dropped.**

- Only the unit test: it reads one stroke, and no law shows that the guard
  changes a plan.
- A pocket that is refused with the guard and has a plan without it (193 inputs
  of the scan): the name of that refusal is `HAIRPIN_LOAD`, so a red law would
  not point at this guard.

**Cost to change later.** Low. If the maintainer changes the limit (question 7
of `4895-b3-hairpin.md`), this law and its two fronts change with it.
