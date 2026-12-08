## #6205 - No `CompSpan` when a program ends after `G40` without an XY cancel line

**What was decided.**
- In `crates/gcode/src/comp.rs`, `Interpreter::lay_down` pushes a `CompSpan` only when `cancel` is `Some(_)`.
- When a program ends after `G40` on a Z-only retract (`G40 G0 Z25.` then `M30`, `M2`, or EOF, or `G40 G0 Z25. M30`) or after a bare `G40`, `lay_down` expands and emits the exact cutter-centre moves and records no `CompSpan` and no note in `toolpath.notes`.
- When an XY cancel line follows `G40` (on the same block or a later block), `lay_down` records one sane `CompSpan` as before.

**Why.**
- `CompSpan` (`crates/cl/src/cl/comp.rs`) models a closed engage-contour-cancel replacement that chains onto `moves[first..=last]` (`p0.from == c0.from`, `p1.to == c1.to`, `p0.arc.is_none()`, `p1.arc.is_none()`). The post-processor (`crates/post/src/post/program.rs`) relies on that invariant to bracket `programmed` with `G41`/`G42` on the first move and `G40` on the last linear move.
- Without an XY cancel line, the cutter centre stays at the offset XY while the last programmed element ends at the programmed XY (and may even be an arc when `G40` follows an arc directly). Building a `CompSpan` in that state always failed `CompSpan::is_sane` and emitted the misleading internal-error note `"compensation: a control-compensated span did not chain onto its moves - dropped"`.
- Skipping `push_comp` when `cancel` is `None` matches the existing `radius == 0.0` branch: the simulation receives the exact cutter-centre path, and no false drop note appears.

**Dropped.**
- Weakening `CompSpan::is_sane` to allow an unchained end or an arc tail. That would break the chaining guarantee checked by `crates/cl`, `crates/post`, and project serialization, and would allow invalid `G40` placement if re-posted.
- Synthesizing a fake XY cancel move from the programmed end to the offset end. That move does not exist in the NC program and would alter geometry (or gouge at cut depth when no Z retract precedes `M30`).

**Cost to change later.**
- Local to `crates/gcode/src/comp.rs` (if `CompSpan` ever gains an explicit open-ended representation in `crates/cl` and `crates/post`).
