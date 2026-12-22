## #5052 - Path rules and action points on the laser and waterjet profiles

**What was decided.**

- The rule set of #4583 (`motion::sheet::rules`) now applies to the
  waterjet profile and to the laser profile, which rides the waterjet
  generator. The corner, cut-end and lead-in rules and the manual action
  points slow the jet or the beam by their feed factor over the stretches
  they name. The slowed moves carry the lower F word. There is no new
  record.
- The lay of the rules over planned contours moved from
  `plasma::path_rules` into `sheet::rules_lay`. The kind's voice and the
  pick reach are arguments. Plasma's notes, errors and pieces are
  unchanged. The note counts locked pieces only for a kind with a THC, so
  the waterjet and laser notes have no THC words.
- An action point projects onto the nearest lit move within 1.5 kerf
  widths, plasma's start/exit pick reach (`PICK_REACH_KERFS`). The
  constant now lives in `sheet::rules_lay`; `plasma` re-exports it, so
  the waterjet generator does not depend on the plasma module.
- New entry points `waterjet_profile_ruled` and `laser_profile_ruled` take
  the rules as their own argument. `waterjet_profile` and
  `laser_profile` call them with no rule. With no rule, the path is
  unchanged.
- Refused by name, at the command door and at generation
  (`waterjet::rules_door`):
  - a THC lock of any rule, any action point, or the small-hole lock.
    A jet and a beam have no torch height control;
  - a named signal on an action point (see below);
  - any rule under control compensation (G41/G42), for plasma's reason:
    the post writes the part contour, so the slowed stretches would not
    reach the program.
- The op params (`WaterjetOp::rules`, `LaserOp::rules`), the project file
  and the MCP params patch use the plasma profile's five keys
  (`small_hole_thc_lock`, `corner_rule`, `cut_end_rule`, `lead_in_rule`,
  `action_points`). Each key is absent when off. The op stamp writes the
  rule bytes only when a rule is set, so each cached waterjet or laser
  path keeps its stamp.
- The tab and finish refusals of the two kinds moved from
  `OpParams::refusal` into `WaterjetOp::refusal` and `LaserOp::refusal`,
  with the same words and the same order. The rules refusal follows them.

**Why.** The issue asks for the slowdown at sharp corners and at the cut
end on the laser and the waterjet, with no THC, and for a named refusal of
a THC lock. A lock that cannot be voiced must never be dropped in silence.

**Dropped (follow-up issues).**

- Named signals on the waterjet and the laser. A signal span must lie
  inside a lit span of the record (`cl::spans_sane`, and the post engine's
  signal law). A waterjet or laser `Toolpath` has no lit record yet: the
  jet record of #1882 (`cl::WaterjetCut`) is not attached to the path, and
  the laser has none. The follow-up first attaches a jet / beam lit record
  (dump, cache, stream, post), then carries the signal spans on it. Until
  then a named signal is refused by name.
- The UI property page for the rules (as for plasma at first). MCP and
  the project file carry them.

**Cost to change later.** The keys are plasma's and additive. Lifting the
signal refusal needs the record above, and no file change.
