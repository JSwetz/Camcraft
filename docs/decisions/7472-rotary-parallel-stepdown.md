## #7472 - A radial stepdown on Rotary Parallel, skipping air (slice 1: the kernel)

**Decided.** `motion::multiaxis::rotary_parallel_ladder` cuts Rotary
Parallel in radial levels of one stepdown from the setup stock's outer
radius about the axis down to the operation's stock to leave, on the
shared ladder of #7470 (`rotary_ladder`: `Ladder`, `allowances`,
`level_floors`, `Air::hold / spans`), not a fork of it. This PR is slice 1
of two: the kernel, the ladder and their pins. Slice 2 adds the Passes-tab
fields, the project file and MCP (`add_operation` / `edit_operation`),
and calls the ladder from the generate arm when a stepdown is set. Until
then no user path reaches it, and Rotary Parallel with no stepdown is the
kind as it was.

- **One plan, held per level.** Rotary Flow (#7470) re-plans its pattern
  for each level. Rotary Parallel plans its laid raster ONE time, at the
  stock to leave (#7409's grown ball, `rotary_leave::grown_finish`). Each
  level holds the plan's ball centres outside its own floor (`Air::hold`),
  cuts only its spans that meet stock (`Air::spans`), and links them by the
  kind's own radial relink (`rotary::Laid::linked`). The last level is the
  plan itself. So the levels are the same pattern as the finishing pass,
  as the issue asks, and the planning cost is one pass's. To do that,
  `rotary_parallel_about` is split into its plan (`rotary_parallel_laid`,
  returning `Laid`) and its world exit (`Laid::linked`: relink, pose,
  notes), moved to `rotary/laid.rs` without a change of behaviour. The
  end-face note's text stays in `rotary.rs` (`end_face_note`, which
  `Laid::linked` calls): the site test quotes it from there, and
  `rotary.rs` is a site-step input where `rotary/laid.rs` is not.
- **With no stepdown the moves are the same.** The split and the moved
  helpers (`grown_finish`, `rotary_links::cut_runs`) change no move.
  Pinned inside ONE run, so it holds on every host:
  `multiaxis::rotary::laid::unchanged_tests::with_no_stepdown_the_moves_are_those_of_main`
  compares the head's `rotary_parallel_leave_avoiding`, on the Debug text
  of the whole program (an `f64`'s Debug text is its shortest round-trip
  form, so equal text is equal bits), with `main`'s own bodies of
  `rotary_parallel_about`'s tail and of the leave entry copied into the
  test over the same pieces (eight cases: no stock, a blank, 0.3 mm stock
  to leave, a 3 degree lag, the sloped-entry law, no stated stepover, and
  a "Do not touch" patch at 0 and 0.3 mm). It replaces a stored FNV-1a
  digest of the programs, which was bound to the host's floating point:
  red on macOS arm64 with the kernel unchanged (review of #7831).
- **The floor holds ALONG each move, not only at its ends** (the change
  request on #7380 of 2026-12-18, 11:14Z: "stations held is not a floor
  held"). The hold moves stations. Between two held stations the straight
  chord dips under the floor by its sagitta `need * (1 - cos(turn / 2))`.
  `turn` is the angle the chord turns about the axis, and `need` is the
  floor plus the ball. A raster pass lies in a plane beside the axis, not
  through it, so one chord can turn far (up a shoulder, round an end
  face). So the plan's cut is made dense one time, for every level
  (`rotary_parallel_dense`): no chord turns by more than the angle whose
  sagitta at the stock's radius plus the ball is the chord budget
  (`min(tolerance / 4, ARC_FIT_TOL)`). Then:
  - a held chord stays within one budget of its floor (the hold keeps
    each station's azimuth, and no `need` passes the stock's radius plus
    the ball);
  - a chord from a held station to one outside the floor dips by no more;
  - a move with both ends outside the level above's floor is that level's
    own move, which is what the shared retrace test assumes.
  - A chord that meets the axis line (no azimuth to hold along) is
    refused by name.
  - The pose is the kind's own (`rotary::posed`). With no lead and no
    lag it is the radial of the move's end centre. Under a lean it stays
    within `lead + lag` of it, and the ball drifts off the chord by
    `r (1 - cos(theta / 2))`.
  - Pinned by sampling the controller's own blend of tip and pose at 33
    points along every non-rapid move, quiet (within 0.0125 mm of each
    floor) and under a 3 degree lag (within that drift).
- **The level count** reads each dense chord's nearest approach to the
  axis, less the planned ball: the lowest place the plan's ball reaches,
  not only its stations. `n = ceil((R - low - s) / stepdown)`, capped by
  max passes as #7470 refuses it.
- **Air.** The shared two tests of #7470: outside the blank's enclosing
  cylinder (the chord's exact nearest approach, less the ball and its
  pose drift), and, with no lead and no lag, a retrace of the level above.
  A pass is cut only on its spans that meet stock. As in #7470, the stock
  is the setup's blank: the in-process stock of the setup's earlier
  operations is not read here; #7511 and #7574 track it for every kind.
- **A dropped level.** A level with no span is dropped and named in the
  notes. On Rotary Parallel this happens only where the plan's lowest
  station and its lowest chord straddle a floor, a window one chord budget
  wide, so the level loop is pinned on its own
  (`rotary_parallel_ladder::tests`), with a stand-in for the cut.
- **The links** are the kind's own radial relink on cylinders raised to
  `max(R + r, rho_mesh + r + s)` plus two chord budgets (ball centre), so
  no rapid meets the blank; the note names the raised cylinder. Levels
  join with a rapid that the relink rebuilds as its own link.
- **Proofs.**
  - Each held move is proved against the part for the planned ball
    (`Plan::proved`). The hold moves a centre out along its radial. That
    is free of the part on a shape of revolution with no undercut. Beside
    a wall that faces across the radial (a keyway's side) it is not: the
    level is refused by name ("cannot back out along the radius"), never
    cut. Pinned on a keyway.
  - The whole joined program then goes through the swept-ball guard
    (`rotary_flow_guard::prove_within`, `prove_path` with a slack) with
    the real ball against the bare part, as Rotary Flow's ladder does.
    The slack is the kind's own tolerance: Rotary Parallel's raster holds
    the part only within it, and its finishing pass comes 0.0009 mm under
    the ball at the test bar's shoulder. Rotary Parallel on `main` has no
    swept-ball guard at all, so this adds one at the kind's own law rather
    than refusing the kind's own finishing pass.
  - **The bound.** The slack is the operation's `tolerance`, and the
    scallop ceiling (`rotary_leave`, before any plan) keeps the tolerance
    below r/2, so no move may come more than that tolerance, and never
    r/2, under the real ball. With slack 0, `prove_within` is `prove_path`
    exactly, so no guard on `main` is looser. The one slack applies to
    every move of the program: feeds, plunges, links and the joins between
    levels. The links and plunges get the same slack as the raster because
    each one starts or ends at a plan station, which the raster itself
    holds only within the tolerance: a plunge's last stretch into a
    station comes as near the part as the station's own feed, so a tighter
    slack on non-feed moves would refuse the plan's own entries. (The
    internal review measured non-feed moves 0.149 mm under the ball at a
    0.9 mm tolerance, accepted under that slack.)
  - **Pinned.** `rotary_flow_guard_tests` holds the slack exact on a
    plunge through a floating facet: at slack 0.05, 0.0499 mm under the
    ball passes and 0.0501 mm is refused; with slack 0 both are refused.
    `rotary_parallel_stepdown_wall` holds the whole-program call end to
    end: a stepdown deeper than the stock makes one level, so no move is
    held and `Plan::proved` reads nothing, and the plunge into a pass
    beside the keyway's side runs down the radial, which leans into that
    side, 0.17 mm into the ball. The guard refuses it by its own message
    ("(a plunge) sweeps the ball"). Removing the call, or widening the
    slack ten times, plans that program (both mutations go red).
  - Verify's radial field law (`sim::verify::rotary_hits`) carves the
    stock move by move, so each level's shank and holder are judged
    against the stock the levels before it left. Pinned: a 2.5 mm flute in
    4 mm of stock strikes the shank on more than 50 moves of one
    full-depth pass, and on none at a 1 mm stepdown.
- **Refusals by name**: no stock, empty stock, a stock with no finite
  radius, a stated radial Top or Bottom (the ladder reads its top from
  the stock and its bottom from the part), the sloped-entry law (a level
  enters each span along the radius, so it needs a centre-cutting ball),
  a stock the plan never reaches, a stepdown or a cap out of range (the
  shared checks), a pass through the axis line, a held move into a wall.

**How this slice reads the issue.** The issue's Expected 2 says each
level is the pattern "offset radially from the model by an allowance".
This slice cuts each level as one plan, at the stock to leave, held
outside a cylinder floor (the #7470 ladder): no level comes deeper than
one stepdown into the stock the level above left, and the last level is
the plan. That is the same pattern, offset outward by the hold rather
than re-planned at each allowance. Expected 3 (the stock the setup's
earlier operations left) is not read here: the air test reads the
setup's blank, as #7470 does, and #7511 / #7574 track the in-process
stock for every kind. So slice 2's `Fixes #7472` closes the stepdown and
the air skip on the blank, and leaves Expected 3 to those issues.

**What #7328 and #7380-style long chords will need.** Both assumptions
above are Rotary Parallel's as it is on `main`: dense stations, and a pose
that is the station radial (or within the lean of it).
- #7328 (Rotary Parallel on parts that are not shapes of revolution)
  must keep the plan's cut a polyline of ball centres in the laid frame
  that `rotary_links::cut_runs` can read. If its passes carry their own
  poses (a normal-led tilt rather than the radial), the air test's drift
  bound and the floor's sagitta bound must read that pose's turn, not the
  station radials', and the retrace test must compare poses, as #7470
  already says for a lean.
- A long chord across a flat (#7380, the rotary long-chord preference)
  turns little about the axis but runs far along it. The dense split here
  reads the turn only, so such a chord is kept whole and its sagitta is
  bounded. But if a long chord is built AFTER the hold (a level's span
  joined into one chord), the hold's per-station floor no longer bounds
  the chord. The long chord must be made before the dense split, or its
  dip read against the floor along the chord, as the pin here samples.

**Dropped.**
- Re-planning the raster per level, as Flow does: the same program for
  `n` times the cost. The plan does not depend on the level.
- Splitting chords by length, not by turn: a fixed step adds stations on
  every straight meridian chord for nothing, and still misses a short
  chord that turns far.
- Proving the program with `prove_path` at the real ball and no slack:
  it refuses the kind's own finishing pass.
- The UI, the project file and MCP in this PR: slice 2, per the claim.

**Cost to change later.** The in-process stock replaces the air test's
body in `rotary_ladder` for every kind. Slice 2 adds the fields and one
generate-arm branch; the kernel's API (`ParallelJob`, `Ladder`) is final.
