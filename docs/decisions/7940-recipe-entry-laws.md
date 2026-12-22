## #7940, #7943 - Laws for the entry refusals of the trochoidal recipe

**Decided.**

- The check that the entry is a helix centred on S (`centred`,
  `RECIPE_ENTRY_OFF_SEED`) has two causes. Both can be reached through
  `trochoidal_recipe`, and each one has a law in
  `crates/pathkernel/tests/laws/trochoidal_recipe_refusals.rs`:
  - the entry is not a helix: the slot 100 x 40 with a Ramp entry at S;
  - the helix is not centred on S: S is 3.1 from the wall and the chord
    tolerance of the entry stage is 0.2. The seed check passes (the disc of
    radius 3 fits). The outer polygon of the circle does not fit in the legal
    room, so the entry stage takes the clockwise helix on the other side of
    the first cut, two radii from S.
- The text of the refusal says "the recipe", not "the spiral recipe": the
  Spiral recipe and the Trochoidal recipe return the same constant. The check
  itself does not change.
- The law of the seed refusal compares the exact stage and reason
  (`Stage::Entry`, `SEED_NO_ROOM`). S at Y14 is 1.8 from the wall of the
  clearing region (half width 15.8), not 6.

**Why.** Without the check, the ramp gives a plan with no flat circle under
the opening spiral, and the helix off S cuts its circle at a different place.
A seed law that takes two stages and no reason also passes on a different
refusal.

**Dropped.**

- One constant for each recipe: two texts for one check.
- Only the Ramp law that #7940 asks for: a mutation that keeps the kind check
  and drops the centre check stays green with it.

**Cost to change later.** Low. Two laws, one text; no caller outside the laws.
