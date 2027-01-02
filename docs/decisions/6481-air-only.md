## #6481 - Prove each Air Only descent

Keep Air Only off by default. A non-centre-cutting tool can currently
enter where the central part of its disc is clear and the rim still meets
material. Changing that rule for every tool would change existing jobs.
An explicit choice lets a machinist require clearance around the entire
cutter, even with a centre-cutting tool.

Check the final motion after planning. A check at the first entry alone
misses later links and fallback strategies. Enclose the entire descent, including a
ramp or helix, at its deepest point. Require the cutter plus a 0.1 mm
radial margin to clear the stock or fit in proved empty columns. Add
0.01 mm for coordinate rounding. A conservative bound can reject a safe
path around a corner. The margin is a fixed geometric allowance.
Making it adjustable later would require a persisted dimension, command
validation and controls.

Use the stock evidence from earlier operations. Recognizing milled holes
a second time would couple this policy to one way of removing material.
Keep pass ordering with the path planners. A refusal is preferable when
the selected path lacks a proved entry. New planners can reuse the same
final check.

### Independent plunge replay

Use the single-island OBJ and MCP requests from
`crates/app/tests/rest_adaptive_op/air_only.rs`. Before enabling Air Only,
verify and post to LinuxCNC. At upstream commit
`d12819eebffd95867a75f0bf8f287f779c77d619`, Adaptive Auto fell back to
Offset rings. Verification accepted the program. Line 402 fed vertically
from Z12 to Z6.5 at X32.885 Y8.540, F300.

To check the overlap independently, place 0.05 mm cells across the box
from X−52.25 Y−49. At Z6.5, remove centres within 4 mm of each preceding
floor segment and directed arc, including each helix landing point. Count
remaining centres within 4 mm of this descent. The resulting area was
3.88 mm², or 3.807 mm² at 0.025 mm spacing. No measured cell lay within
the central 2 mm radius. An additional check credited even the entire
projected helices and required 0.05 mm extra distance from earlier sweeps
and the cutter edge. At 0.01 mm spacing this still left 33,268 whole
cells, or 3.3268 mm², under the cutter.

### Limits of the proof

Restrict generation to upright work in one setup. Carried stock and
tilted operations need a proof in the transformed frame. Credit earlier
operations only with a conservative replay of box stock. Exclude prior
paths with controller compensation or cutter shapes the replay cannot
bound. A square end mill may also reuse its own earlier sweeps. Other stock shapes use the
enclosing bounds and the declared stock error.

A translated pattern copy would need a new proof at its destination.
Controller smoothing can change a proved path. Refuse these combinations
and protect the original cuts of an earlier pattern used for entry.
Recheck saved paths on generation after opening a project. Require
project version 119 only when the policy is enabled so older readers
cannot silently drop it.

A cut recipe with Air Only takes library version 6. Version 5 ignores an
unknown key, and the decision of #10006 gives a later key a new number.
Dropped: Air Only in version 5, which is safe only if both ship in one
release.
