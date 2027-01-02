## #9604 - A model imported over a built-in vise or accessory

**Decided** (class rule of comment 8304840492, review 8304748213). The seat
check judges with the recorded sizes as before, at an own and at a carried
stock, so no hold gets lost. Each vise and accessory with another solid than its
sizes make, and without a hold, is said as `fixture_seat_not_checked`. The same
solid read in again (corners within 0.0001 mm, facets in any order) is no other
solid. A seat move refuses an other solid by name.

**Dropped.** Taking the sizes out at a carried stock: it lost holds of real
faults (316 of 4,363 jobs of the review) and held jobs with words that were not
true. Also dropped with it: the new hold for parallels that are imported lower
than their sizes. The warning says that their seat is not checked.

**Limit.** A model imported over a mod vise jaw gets no such line: its sizes
judge it as before, and only a piece that stands at the jaw is told of the
imported shape. This is the same on `main`. It is issue #10573.

**Not decided here.** To judge the imported solid itself.

**Cost to change later.** Small: the seat check only.
