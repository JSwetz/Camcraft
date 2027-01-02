## #3325 - Circular: the last ring cuts one turn that ends on the exit ray

**Decided:** The last ring of a flat Circular starts and ends on the exit ray. The path is made right; no check is changed.

- An exit point alone: the whole ring plan turns until its last ring stands on the exit ray. The links between the rings stay the half circles of #5872.
- A start and an exit point: on the last level the last ring is seated on the exit ray. A link of tangent arcs between the two rings joins it. Where that link is not proved clear, the tool lifts to the ring.
- That link keeps clear of a lead-out: where it turns more than once, its middle circle stands half way between the ring beside the last one and the end of the lead-out. A lift in place of a link that crosses is taken only where the tool does not go down into uncut stock. Else the exit point is refused by name: the last ring can be the finished wall.
- With Inside first the last ring is the finished wall. There no part of the cutter goes down into stock, not only its core, and this holds for each lift that stands in for a turn link that crosses a cut (the way down of the level too) or that has no room. With Outside first the last ring is an inner one: where its turn link fails, the tool lifts and goes down there as each lifted ring link does, and the path says so where that stands in for a helix or a ramp.
- A circle of one ring with both points: the ring closes on the start ray. The tool then crosses the cleared middle, on a line, or on a bow where the entry helix stands in the way. To the ray opposite the start the bow is the first way, so each turn of the work frame has one answer.
- An exit ray that is nearer to the start ray than the shortest arc that posts (0.01 mm), on a circle of one ring, is the start ray. So is each ray of a ring with a radius under 0.01 mm.
- The planner reads its own path with the law that holds the post (feed moves that cross at one depth). Where two moves cross, it tries the lift or the bow. If that crosses too, it refuses the exit point by name, with what to change. The words name the lead-out only where one is set. A job that is refused without the exit point too keeps its own reason.
- A lead-out that is longer than the stepover, with Inside first, runs over the ring beside the last one. The metal there is already cut, but the crossing law holds such a path and is not loosened here: it is refused by name. The same lead-out with a start point alone is #10474.
- A saved Circular with an exit point is made again one time (a salt for this case only).

**Why:** The last ring cut a full turn and then ran on, over its own cut, to the exit ray. Two arcs on one circle at one depth are what the crossing law must hold: 320 of 384 jobs of a table of 24 exit rays were held at the post, and the words did not name the exit point. One turn that ends on the ray cuts nothing two times, so the law has nothing to hold.

**This replaces** a part of the earlier decision "Circular: start and exit points seat the rings": an exit alone kept the planner's start and the last ring ran on. Now an exit alone turns the start too.

**Considered and dropped:**

- To keep the planner's start as one more way for an exit alone. No circle was found that has room for its entry on the planner's rays and not on the turned ones.
- To let the crossing law pass arcs on one circle. It loosens a check for each operation, and an arc on an arc is also what a true fault looks like.
- To run on to the exit ray at a small height over the floor. It cuts air or rubs, and it marks the wall.
- To lift to the exit ray each time. It is a second entry on the last ring, and it leaves a mark on the wall that a tangent link does not leave.

**Cost to change later:** `circular_picks.rs` and `circular_turn.rs`. No stored field and no file format changes.
