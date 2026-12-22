## #2588 slice 1 - the sim job of one setup

**Decided.**

- A sim job is the existing `camcraft.sim-bundle.v1` directory, with one
  optional manifest entry, `sim_bundle.plan`. No second format. A bundle
  without the entry loads as before; a bundle with it needs no `program.nc`.
- `plan.operations[]` lists the operations in program order: `name`,
  `tool_number`, `work_offset` (1 = G54 .. 6 = G59), `clearance_z_mm`,
  `retract_z_mm`, `file` and `bytes`. The file holds the cutter-centre path
  in the CL text format, which rounds to 1 µm.
- **The frame.** Every solid, path, height and work offset origin is in the
  setup frame, in mm: the frame the toolpaths are generated in. The part is
  turned by the setup's alignment; the stock, the fixtures and the work
  offset already stand in that frame. `wcs_frames` names the one work offset
  of the setup, with its origin and the identity axes. A program coordinate
  is the setup coordinate minus that origin.
- An upright cylinder and an axis-square box are written as analytic stock
  (a cylinder mesh holds less than its disc). Any other stock is its mesh.
- The machine table is listed as workholding where the machine states one.
  With no fixture model beside it, `fixture_status` is `partial`.
- A fixture mesh that is not closed is written with `closed: false` and the
  reason; the loader falls back to its box.
- `tools.json` gains the optional `shank_dia_mm`, the diameter from the
  flute length to the stickout. Holder segments are stacked from the
  stickout.
- Nothing sets `collision_free_claim`.
- What the job cannot state is refused by name and nothing is written. The
  job is built in a sibling folder, loaded with the sim's own reader, and
  renamed to the destination, which must be new or empty.

**Refused, left for later.** Stock carried from an earlier setup (no read
gives the cut body as an exact mesh). Tools other than end, ball and bull
mills (drills, taps, chamfer and other forms), indexable cutters and drawn
necks. Lathe, sheet, jet, wire, multi-axis, tilted and indexed work. Posted
patterns. Rotated or flipped work offsets, inverted machine axes, offsets
past G59. Parts and fixtures of reduced mesh fidelity.

**Why.** A job that is silently wrong makes a later check pass falsely.

**Cost to change later.** Small for new fields; the frame is the part a
reader depends on.
