## #9500 - Parallels under stock in a vise with soft jaws

**Decided:** When soft jaws stand in a built-in vise, `InsertAccessory` (`UnderStockInVise`) fits the parallels between the clamping faces of the soft jaws, sets the drop height from the lower of the two active jaw tops, drops the soft jaws together with the vise in one undoable command, and refuses by name when the remaining room is too narrow.

**Why:**
- Fitting against the bare vise opening made the pair wider than the room between the soft jaws, and lowering only the vise left the soft jaws floating above the vise floor.
- Measuring `above` from the effective jaw top (the soft jaw top on each side that has a soft jaw, or the vise jaw top on a bare side, taking the minimum of both sides) ensures that shorter soft jaws on a taller vise (such as 25 mm soft jaws in a 6 in vise) still reach and grip the stock after the drop, and taller soft jaws still leave `above` mm of stock exposed.
- Reading the clamping faces with the same `across.0.min(own.1 - thickness)` / `across.1.max(own.0 + thickness)` rule as `seat_check_soft::out_of_place` keeps the fit conservative for reversed or sunk plain jaws and guarantees zero seat-check findings after placement.
- For a later setup with carried stock and soft jaws, the vise opening is kept unchanged rather than closed onto the bare jaws, and the pair's seat is checked against the soft-jaw room.

**Considered and dropped:**
- Measuring `above` from `vise.jaw_height` even when soft jaws are present: on a `6 in` vise (`jaw_height = 44.45 mm`) with `25 mm` soft jaws and `above = 11 mm`, this dropped the soft jaws completely below a `15 mm` stock and triggered a seat-check hold.
- Opening the fit into a soft jaw's through-nest: the issue specifies fitting between the clamping faces of the soft jaws; through-nest placement stays a manual spacing override if desired.

**Cost to change:** Low. All soft-jaw fit logic lives in `crates/app/src/commands/accessory_soft_jaws.rs` and leaves the plain-vise `accessory::fit_parallels` path unchanged.
