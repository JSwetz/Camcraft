## #7776 - Straight walls plan as line parts, and sharp inside corners get their corner places

**Decided:**

1. **`fit_lap` splits one lap into parts by proof: a proved round run becomes one arc, an exactly
   straight run becomes one line, and a run that is neither is written as its exact chords.** The
   arc branch is `fit_round`'s greedy longest-fit with the joint step-back, so a round lap splits
   identically to `fit_round` (a law test pins the two decompositions equal). The straight branch
   takes the longest exactly collinear prefix (cross product exactly 0.0, mirroring the collinear
   case of `centre3`). `MAX_FIT_ARCS` counts all parts. *Dropped:* the old refusal of a straight
   wall (the defect #7776 reports); chords for everything (a chord cloud hides a round wall behind
   the tolerance and loses the G2/G3).
2. **A line part is one G1 to its end point, and a line-to-arc junction carries no joint law.** A
   line has no tangent, so the joint step-back applies only between two adjacent arc parts. A sharp
   corner between parts is a legal NC corner: the machine decelerates at it like at any corner.
3. **Corner places are derived at plan time from the clearing region with `rho = leave`.** `level()`
   builds the clearing (inside selection at the leave), calls `boundary::corner_places(&clearing,
   leave, tol)`, and gives the places to the finish recipe. There is no persistence record: the
   places are a function of the clearing and the leave, and both are known at plan time.
4. **`rho = leave`, not the tool radius and not zero.** The rest bound is exact when rho equals the
   corner rounding of the earlier pass. A roughing that leaves `leave` on the wall can round a
   corner up to `leave`, and `rho = leave` explains that rest; a sharp corner has rest 0 and the
   bound passes with or without a place; `leave = 0` needs no places at all. *Dropped:* `rho = r`
   (tool radius) — at a 90° corner with r = 3 and leave 0.2 the bound would allow up to
   r(√2 − 1) ≈ 1.24 mm of rest the finish never cuts, which hides real rest (a silent wrong
   answer); *dropped:* `rho = 0` — every round tool rounds the corner of an earlier pass, and with
   no places the bound has nothing to explain them, so a correct finish is refused false
   (`round_of` needs rho > 0).
5. **Sharp inside corners keep the physical rest of a round tool.** The lap reaches the corner
   places exactly (a law test pins the lap corner to the clearing corner), but a round tool cannot
   cut a sharp inside corner to zero rest. The tests pin no gouge and no rest at the wall middles,
   not at the corners.
6. **`fit_run` is a free function that takes the carry for one fit.** The two fits return different
   types, so the recipe loop needs one generic call per fit; a closure over the carry would borrow
   it twice (once to fit, once to `take`).

**Why:** the issue's "Done means": the fit takes lines, the app gives the corner places of the
earlier passes, and a square pocket plans with no gouge. `rho = leave` was confirmed empirically:
the square-with-places law case passed first try (4 places found at rho 0.2, the finish accepted
them, the lap corner exact).

**Not changed:** round walls. `fit_lap` splits a round lap identically to `fit_round`, so every
round-wall law, the round-pocket app pin and each refusal stand as before.

**Cost to change:** low to medium. The rho choice is one argument of `level()`; `FitPart` is
additive (a new part kind touches `fit_lap` and the writer's `parts()` only); the bound is its
only consumer.