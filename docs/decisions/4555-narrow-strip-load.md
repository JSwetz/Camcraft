## #4555 - Path kernel: a strip of stock narrower than one cell reads load

**Decided.** The stock raster of the load stage (`crates/pathkernel/src/load/law.rs`,
`Stock::new`) is an outer bound of the material at its boundary. `StockRead` gets a
required method `boundary()`: the loops that bound the material. After the cell centres
are read, each cell that a boundary edge touches is marked as material. Each edge is cut
into pieces at most one cell long, and each cell that the box of a piece touches is
marked (the box grows by 1e-6 of a cell). `ShapeReader` and `Left` (stock less the part)
give their region loops; `Left` gives the loops of both regions. `Bored` owns no bore
loop, so it gives the inner stock's boundary (the bore is air, not a material edge).
`Solid`, `Counting` and the closure stock name no loop; the stage then reads the cell
centres only.

**Why.** A strip narrower than one cell can fall between the cell centres. The cut down
the strip then read zero load (pin: 20001 of 20001 reads at one offset). A marked cell
holds some material, or touches the boundary from the empty side; the read can only be
too high, never too low. The method is required, not defaulted, so each new reader must
say what it knows. The test uses no new exact float compare at the load limit: the
marking compares only floored cell indices, so it does not add a platform-dependent
decision (#4606).

**Dropped.**
- Sub-sampling each cell at more points: it moves the gap to a smaller width, it does
  not close it.
- An "unknown engagement" result for a narrow strip: the reader can say where the
  strip is, so the stage can bound it instead of giving up.
- A conservative `clear` (clear only cells fully inside the tool disc), for the sliver
  that two cuts leave between their discs. It keeps a band of about 0.7 cell at each cut
  rim, which raises each later read (about +0.018 ae/D at a cell of D/40) and moves the
  K3 plans and `over` counts. Filed as #4615, pinned by the known-fail test
  `load::law::tests::a_sliver_left_between_two_cuts_reads_load_at_each_offset`. The
  marker lives in `pathkernel`, which is not a heavy crate, so the heavy lane does not
  run it; the test stays ignored.

**Re-pinned reading.** `k3_load::kernel_load_control_round_the_disc_and_the_dog_bone`
(motion `kernel_laws`), measured on base `e1950642`: disc Outside with constant
engagement went from [344, 122, 0] to [350, 122, 0] (meter moves above the limit,
worst degrees, unnamed). The six new moves are on the stock edge line, the known
class of #4272. The link read of #4260 still names them, so the unnamed count stays
0. The other seven rows and the worst angle are unchanged.
`link_load::the_load_stage_reads_the_stay_links_and_names_a_full_width_approach`
moved the same way on the Outside rows: disc "material round it" over places
197 to 200, dog bone 205 to 209. The full-width approach stays the one place
on the dog bone. Accepted: the marked edge cells move a few passes near the
stock edge; the stage reads no less load anywhere.

**Cost to change.** Local to `law.rs` and the `StockRead` implementors. A reader with
an exact area query could replace the marking later.
