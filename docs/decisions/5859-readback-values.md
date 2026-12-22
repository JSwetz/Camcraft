## #5859 - A read-back finding carries the planned and the posted value (item I5)

**Decided.** A read-back finding that compares a value of the plan with a
value of the posted program carries both values as data, next to its message.
The messages, the rules, the verdict and `blocks_post` do not change.

- **`Finding.compared: Option<Compared>`** in `camcraft_gcode::readback`, and
  the same field on `ReadbackRow`. `Compared` has a `quantity` and the two
  sides `planned` and `posted`. The rule fills it where it makes the message,
  so no text is parsed.
- **The quantity gives the axis and the unit.** Ten quantities: `program-unit`,
  `pass-depth`, `hole-bottom`, `tool-number`, `length-offset`, `work-offset`,
  `cycle`, `spindle-direction`, `clearance-height` and `retract-height`. A
  position is on Z, in mm (also for an inch program, as in the message), and
  is not rounded.
- **JSON.** Each row of `post` and `get_readback` has a new field `compared`:
  null, or `{quantity, axis, unit, planned, posted}`.
- **A null side has one meaning: there is no such word.** `posted` is null when
  the program states none (a missing `G43 H`). `planned` is null when no
  Klartext cycle writes the planned cycle. A position that is not a finite
  number gives no pair at all, because JSON would show it as null.
- **Only a value of the plan is `planned`.** The clearance and the retract
  height are values of the planned operation; there the planned value is the
  lowest Z allowed.
- **No rule reads the pair.** A finding with two equal values is still a
  finding.

**Left out.** `travel-limits` (the stroke of the machine), `path-tolerance`
(the tolerance of the machine) and `rapid-in-stock` (the stock top of the
setup, or the depth that the program cut so far) compare the program with a
limit that is not in the plan. The name `planned` would be false for it. These
findings have no pair. A field for a limit can come later as an addition; that
is for the maintainers to choose.

**Dropped.** Numbers from the message text (the fault that #5859 removes); a
plain pair of numbers (a unit, a cycle and a missing word are not numbers).

**Cost to change later.** Low for a new quantity. The names that clients read
are pinned by tests.
