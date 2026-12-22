## #8076 - Grbl 1.1 post: an indexed A for a tilted operation (slice 1)

**What was decided.** On the machine model "Grbl 4-axis", with one work-turning
A about +X, `grbl.cps` indexes A for a tilted operation. At the first motion of each
section it writes `G53 G0 Z<safe_retract>`, then `G0 A..` alone, then `G0 X Y`
at that height. The cut follows as 3-axis moves in the turned frame: the tip
relative to the work offset, turned by -A about X. An upright section states
`G0 A0` the same way (`uprightReturn = true`). This is the design of
`linuxcnc.cps` (#6743) and `grblhal.cps` (#714). Every other machine
file, a stated A included, keeps its output and its refusal text. The program
ends at the angle of its last section, as those two posts end: each program
states its own A before its first X Y move.

**Open: the maintainers decide.** This PR takes one reading of each so that
there is something concrete to judge.

1. *Does A output belong in this post?* Stock Grbl 1.1 has three axes. The PR
   puts it in `grbl.cps`, for one machine model. The other choice is a post
   of its own for the multi-axis builds; the code would move as it is.
2. *What turns it on?* Three readings:
   - *The model name "Grbl 4-axis"* (this PR, the narrow one), as
     `grblhal.cps` reads "grblHAL 4-axis". No other file changes. A user who
     renames the template loses the A output: its tilts are refused.
   - *A stated A*, as `linuxcnc.cps` reads it. A user's own file works under
     any name. But a file of another make, posted through Grbl 1.1 by mistake,
     then writes `G0 A0` in each upright program, which stock Grbl does not
     read. The review of PR #8102 named this.
   - *A post option*, off by default. The user says that his build has an A.
     It is the most explicit, and one more thing to find and to set.
3. *Turned setups.* `PARAM PartTurn` on a Grbl 4-axis machine is refused by
   name. The other A posts write `G0 A0` there with no note of the turn. The
   refusal is the conservative reading until decision 3 of the issue.

**Where each dialect choice comes from.** Documentation only; no firmware
source was read.

| Choice | Page |
|---|---|
| Stock Grbl has X, Y and Z only, so the template and the header name the build | Grbl wiki, Home: "Grbl is for three axis machines. No rotation axes (yet)" (https://github.com/gnea/grbl/wiki) |
| Builds with more axes exist | grbl-Mega-5X, repository description: "5/6 Axis version of Grbl" (https://github.com/fra589/grbl-Mega-5X) |
| `G53`, `G0`, `G1`, `G94` | Grbl wiki, "Grbl v1.1 Commands"; the same words in the grbl-Mega-5X wiki, "Grbl Commands" |
| A is in degrees and is never scaled by `G20` | RS-274/NGC (NISTIR 6556). The FluidNC wiki says it for its own A, B and C. No Grbl page says it |
| +A turns the part so that its -Y face comes up | Our pose convention (`tool_rh`, `assets/machines/AGENTS.md`). The control's own direction is a bench check |

**Refused by name**, each with a pin: an A that turns inside an operation; a B
or C tilt; an A past the stated travel, or no stated travel; no stated safe Z
(also for an upright section, because its `G0 A0` needs one); an arc or a drill
cycle on an indexed A; a move with no angle in or after an indexed section; a
first feed with no stated start or feed rate; a turned setup; a work offset
turned about Z; an A that is not a single A about +X that turns the part
(another direction or sign convention, a rollover, a pivot, an offset, a parent,
RTCP).

**Considered and dropped.**

- `G61` in the header, as `grblhal.cps` writes. Exact path is the only path
  control that Grbl 1.1 lists, so there is no other mode to leave.
- A check of the angle against the stated resolution, as `grblhal.cps` has. A
  is written to 0.001 degree and the frame turns by the written angle.
- A stop at each index, turned setups and `G93`: later slices of #8076.
- Drill cycles on an indexed A. This post writes a cycle as plain moves, so
  it is possible later; the dwell check reads the hole in world Z today.

**Not verified: only a bench test can settle it.** Nothing here ran on a
control. Open facts: the build reads `A` as its 4th axis and in degrees; `G53
G0 Z` moves Z only; `G0 A` finishes before the next X Y move; +A brings the -Y
face up (else invert the axis on the control); the A soft limit agrees with the
file's travel; the table holds its angle during a cut; Y0 Z0 on the centerline
stays right when the part is turned.

**Cost to change later.** One script and its tests, and one template.
