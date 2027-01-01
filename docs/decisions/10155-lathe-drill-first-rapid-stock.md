## #10155 - The first rapid of a lathe's axial drill is judged against the stock that still stands

Agent: rock-mk · mkinney (the law), rock-once-93 · mkinney (the ride's edge,
R on a face, the proof)

A turning post opens an on-centre Drill with one block, `G00 X0. Z<R>`,
from the place where the tool stands. The program does not state that place,
and the clearance height is not in the block.

**What was decided**

- **The law.** The post is refused when stock or part that is still there
  stands over the R plane, at any radius from the axis to the skin. The
  finding is `FirstTraverseLow` with `lathe: true, fixture: false`. Its text
  says to raise the R plane over the top that stands.
- **The premise about the start.** The tool stands outside the radius of the
  stock, and not lower than R. Then each line to `X0 Z<R>` stays at or over
  R, and for each piece of stock over R some start has a line through it. So
  the law needs no start position.
- **What still stands** is read about the spindle: the revolved part and
  stock, less the swept nose of each turning cut ahead, less the holes of
  the axial drills ahead.
- **A Facing takes what is over it.** Where a Facing leaves nothing from the
  axis to the skin, all the material over that station is gone, also when the
  bite was deeper than two nose radii. Only an insert's Facing gives this
  credit. A parting blade gives none, as the prior grid already decides.
- **An outside ride cuts with its edge.** A Profile Rough or a Profile Finish
  gets credit for its nose and also for the stock outside the nose, at each
  station that the nose passes along the spindle. The credit goes out by half
  the size of the insert. Without it, a finish ride that takes a collar off in
  one pass held a correct drill that `main` posts. Half the size is our own
  choice: it is shorter than the edge, so it credits less and not more.
- **Unknown is stock.** A body or an axis that cannot be read gets no
  credit, so its highest point stands.
- **Both reads.** Generation and the live read at the post call the same
  law. The live read replaces a cached `FirstTraverseLow`, so a law in
  generation only would be dropped there. A new stamp salt makes the old
  caches of these drills read Stale one time.

**Why**

- The highest stock can be away from the axis (the rim of a cup, a collar, a
  corner of a box). The R plane check of the drill reads the stock over the
  hole only.
- The answer must not depend on a start that nobody states.

**Considered and dropped**

- **The raw stock top.** It refuses correct programs that face the bar first.
- **The column grid of the program ahead.** On a lathe it is refused whole
  when an operation ahead is not a Facing, and it reads four compass cells of
  each ring, so it can miss the corner of a box.
- **An assumed start point.** The machine model has no turret position, and
  the shipped posts do not all go home before the first tool.

**Limits**

- A start lower than R, beside the bar, is not judged.
- On a mill-turn the R plane check of the drill gives a Facing ahead no
  credit and refuses that drill in generation, before this law. That check
  is not changed here.
- A cut that is not turning or axial drilling (a milled cut on a mill-turn)
  gets no credit: the material reads as standing, and the post is refused.
- An outside ride that bites deeper than half the size of its insert leaves
  the rest of that stock standing in this reading. The post is refused, and
  `main` posts it.
- A ring between two boring passes that are more than two nose radii apart
  reads as standing. The same is true for the other turning kinds that are
  not an outside profile ride or a Facing.
- A wall of the skin thinner than about 0.02 mm reads as gone. It is in the
  tolerance of the revolved outline.

**Cost to change later:** small. The law is one module,
`crates/app/src/operation/first_traverse_turning_stock.rs`. If the machine model
gets a turret position, only the premise changes.
