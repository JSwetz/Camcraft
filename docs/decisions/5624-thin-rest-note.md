## #5624 - 3D Pocket: thin rest stock under two lattice cells is named, not cut

**What was decided.** The residue law of `rest::mask_center` (#1749) stays
as it is: standing area under two cells of the stock lattice gets no ring.
What changes is that the drop is no longer silent. The new module
`machining3d::thin_rest` reads, at each level, what the residue law drops
and an opening by 0.3 of a cell still keeps. If one piece of that area
is eight cells or more, the level is recorded. The path then carries one note that starts
with `THIN_REST` ("3D Pocket planned no pass for thin rest stock"). The
note gives the width under which stock is not cut (two cells, in mm), the
levels, and the tallest read with its XY place and its height over the
level. Both users of the mask say it: the rest leg between its coarse
planes (#5650) and the program mask of a re-machining 3D Pocket.

Two paths that returned no note before are covered:

- A rest leg that plans nothing returns `GenError::Empty`, and `run_rest_with`
  treats that as "the coarse path was clean". The ladder now puts the note
  in that reason, and `run_rest_with` moves it to the notes of the path.
- A masked 3D Pocket that plans nothing was refused with `MACHINED_AHEAD`
  ("the operations ahead already machined this area"). That sentence is
  false when thin stock stands. `masked_empty` now keeps the ladder's reason
  when it names thin rest stock, so the refusal names the stock.

**Why.** The Prime Directive permits a result that is correct or visibly
refused. Stock that a tool can reach and that gets no pass must not read
as a clean result. The issue accepts either outcome: "gets the pass that
reaches it ... or is named in a note with its place and height".

**Why the stock is not cut.** A column lattice shows a wall as a row of
whole cells. A true sliver of one or two cells shows the same row. The
lattice cannot tell them apart. Rings for each such row cut air along
walls at each rest level, and they change the output of each masked 3D
Pocket in the example catalog. A safe cut needs a different measure of the
standing stock (the exact swept area of the earlier passes, or a finer
lattice near walls). That is a new algorithm (`effort:max`), not this
issue's label.

**Why 0.3 of a cell, and eight cells of area.** The standing area is
first cut to the exact outline of the level (`center` grown by the tool
radius). A cell that only straddles that outline shows little inside it.
At a wall along the lattice it shows a strip under half a cell wide. At a
wall across the lattice it shows a tooth: the half cell under a diagonal
has an inscribed radius of 0.29 of a cell. An opening by 0.3 removes the
two, so a clean wall gives no note. `a_clean_upright_wall_gives_no_thin_stock_note`
pins this on a round pin at three lattice sizes. A true strip of 1.1 cells
or more shows 0.6 of a cell or more after the cut to the outline, and it
is named. The first value was 0.4. With it and the area floor, the note
named one of the three levels of the 2.5 mm stair of the test (1.25
cells); with 0.3 it names the three. The cause was not measured: the
likely one is a stair that shows 0.75 of a cell after the cut to the
outline. Stock thinner than about one cell is below what the lattice
resolves, and the stock report has the same limit.

The area floor is for the tip of a wide band. A band of more than two
cells gets its ring, but it ends in a taper at a wall, and the residue law
drops the last cells of the tip. Without the floor the note was said for
the rest leg of `rest_narrow_band`, which rides each band. A sliver along
a wall or a pin is long for its width; a tip is a few cells of area.

**Considered and dropped.**

- No area floor. The note then names the tips of bands that were cut
  (measured on the rest leg of the test, at the default load). A note
  that is said for a clean result is not read.
- Lower `MASK_RESIDUE` so that strips of one to two cells get rings. It
  moves the path of each rest and re-machining 3D Pocket, and a one-cell
  row at a wall is still not proof of stock. Dropped for this issue.
- A held warning in place of a note. No move is unsafe, and decision #4739
  uses a note for skipped levels. A note is consistent with it.
- A finer lattice for the rest leg (`sim_of` takes half the tiling step).
  It changes the simulation cost and each stock report reading.
- An operation state "incomplete". No such state exists for an operation
  (`OpStatus` has `Never`, `Ok`, `Stale`, `Failed`). It is a new command
  surface and a UI change.

**Cost to change later.** Small. The note is one module and three call
sites. A later change that cuts the thin stock removes the levels from the
note by itself: the note reads only what the residue law drops. The words
of `THIN_REST` are pinned by `rest_thin_sliver.rs`.
