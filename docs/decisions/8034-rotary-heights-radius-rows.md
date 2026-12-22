## #8034 - The rotary Heights tab shows only the heights the program reads

**Decided.**

- **Rotary Offset** hides the **Clearance Z** row while its **Clearance radius** is on. The generator never reads Clearance Z on that kind, so the stored value stays in the draft and the row returns, with its number, when the radius is off (`rotary_page.rs`).
- **Except when Clearance Z does not resolve** (for example Top of stock + 5 with no stock yet): generation still resolves it on Rotary Offset and refuses by its name, so the row stays on the page until it resolves (`height_resolves`). Chosen over not resolving it on that kind: `ResolvedHeights::clearance` is a plain number read by the setup sheet, the post readback, the clearance-versus-stock check and other readers, so skipping it would mean inventing a value.
- **Rotary Contour and Rotary Parallel keep the Clearance Z row** beside a Clearance radius, with a short note under it: the radius sets the rapids and links, and a Clearance Z below the work can change the program. A value the program reads is never hidden (`rotary_z_rows` in `heights_page.rs`).
- With the radius on, the **Hop below clearance** note ("above clearance - the hop travels at ... (min of the two)") and the hint that names Clearance Z do not show: the links ride the radii, so they would describe a plane the links do not use (`retract_hop_with`).
- **Top Z** and **Bottom Z** stay beside a Top radius or Bottom radius: they are read there.
- A height that is a radius (Rotary Flow and Rotary Guided: Clearance radius, Retract radius) echoes `(= R ..)`, not `(= Z ..)`. The row says so through a typed editor, `radius_editor`, not through its title. The number is the same.
- Display only: no toolpath, post, refusal, MCP tool or project file changes.

**Measured** (`crates/app/tests/rotary_height_rows_8034.rs`, bar laid along X and standing on Z, tool BN-0600, each op generated twice with only the one Z changed, Clearance radius on):

| Kind | Clearance Z that clears the work (25 vs 40) | Clearance Z below the work (3, -50) | Top Z, Top radius on | Bottom Z, Bottom radius on |
|---|---|---|---|---|
| Rotary Contour, laid | same program | same program | read | read |
| Rotary Contour, standing | same program | **different program** | read | read |
| Rotary Parallel, laid | same program | **different program** | read | read |
| Rotary Offset (both) | same program | same program (also 1e9) | read | no Bottom radius |

- The planner still gets `q.clearance_z` (`rotary.rs`: `stations`) and the radial relink replaces the links only afterwards. So a Clearance Z that does not clear the work still moves the program on Rotary Contour (standing bar) and Rotary Parallel (laid bar). Those two keep the row, with the note.
- With the radius off, Clearance Z is read on Contour and Parallel (pinned).
- Top Z and Bottom Z are stations along the axis; a Top or Bottom radius is a band about it. Two dimensions, both read.
- The Parallel standing bar is refused for both Z values (passes along a standing bar are Rotary Contour's rings), so it adds no reading.

**Why show-with-note, not hide, for Contour and Parallel.** The issue allows "hide the row, or show it switched off with one short reason". A hidden or switched-off row would hide a number that moves the program; the note says what the radius does and what the Z is still for.

**Follow-ups, not filed (the user decides).**

- Rotary Offset: the Clearance Z row stays while the radius is off, though the generator never reads it (`rotary_offset.rs` overwrites `q.clearance_z`).
- A Retract Z hop beside a Retract radius (Contour, Parallel) is replaced the same way; the page still shows both.
- The generator could stop handing `q.clearance_z` to the planner when a radius is on; then the row could hide on every kind. That changes toolpaths and is a separate issue.

**Overlap.** The guide section on height cylinders (#8023) says the Z row still shows: still true for Contour and Parallel, not for Offset with the radius on; the second PR to merge adjusts it.
