## #9692 - The suite `operations`: less reading, the same answers (step 3)

**Decided.**

- Law (d7) (`rapid_stack_lean`) reads the height of a tool band at the points of a lattice. It read each
  point in the plan circle about the band. A leaning flute is a long thin strip in that circle, so most
  reads missed it. `Points::lay` now reads each row of the lattice only where the strip comes to it.
- A point with no stock over it is not read. The law never used the heights there.
- The low end and the high end of a band on a vertical line come from one solution. Before, the code solved
  the same equation again for the band upside down.
- In the rotary tests, `rotary_contact::Facets` keeps the box of each facet. The nearest-point read leaves
  out a facet whose box is farther than the best point so far.

**Why.** A CPU profile of the slow tests: the swarf tests used 93 % of their time in `Points::lay`, and the
rotary tests used most of their time in the nearest-point helper of the tests, not in CamCraft. The first
three points also make the check after each leaning rapid faster for the user.

**Limits that keep the answers the same.**

- The strip is wider than the band by 0.001 mm for each mm of the radius (0.001 mm at the least), because a
  graze counts as a hit. Under a lean of about 1.8 degrees (`sin^2` under 0.001) the whole circle is read,
  as before: there a graze can stand farther out, and the strip saves nothing.
- An axis that is not a unit direction, or a number that is not finite, is read over the whole circle.
- A height of the stock that is no number is stock, and it is read.
- A pin compares the heights with the whole circle, bit for bit, for 400 bands. A second pin does the same
  for the nearest point.

**Dropped.**

- To leave out the real shape of a ball flute where its cylinder adds no height: about 5 % less time in the
  swarf tests, for one more rule in a safety law.
- Fewer places along a rapid, or a coarser lattice: each one changes what the law can see.
- A cache of generated paths between tests: the tests would then depend on each other.

**Cost to change later.** Low. `Points::rows` can give the whole circle again, and no stored data depends on it.
