## #8100 - One tie rule for the start of a branch and for the branch order

**Decided.**

- The start of a branch, when its two ends are at the same distance from S
  within `TIE_TOL`, is the end with the lower polar angle about S. Before,
  an exact compare of the two distances selected it, so rounding decided.
- This is the rule Q17 (`docs/decisions/4895-branch-order.md`) that already
  ranks the branches. One function, `goes_first` in
  `crates/pathkernel/src/order/branch.rs`, now has it for the start and for
  the rank.
- Two angles are equal when the arc between them, at the nearer distance to
  S, is at most `TIE_TOL`. Then the lower index of the branch decides, as
  before.
- A point at most `TIE_TOL` under the axis of the angle 0 has the angle 0.
  Without this, rounding takes a start on that axis from the first place to
  the last place.
- `TIE_TOL` does not change. Its value still waits for the maintainer
  (`docs/decisions/4895-b2-branch-order.md`, question 1).

**Readings** (diamond pocket R25, step 1.6, first front 12, 17 strokes; the
deepest new material of a cut; the limit is 2.0 mm; Linux x86_64).

| Reading | Before | Now |
|---|---|---|
| List order | 3.200 mm | 1.801 mm |
| Front order | 1.801 mm | 1.801 mm |
| Rank of a branch from front to front | changes | does not change |

- The law of the list order (#8082) accepted the two readings. It now pins
  the one reading: no rank change, and a list order at or under the limit.
- The order and the starts do not change when S moves by 1e-12 mm in six
  directions.

**Dropped.**

- The branch index as the only tie-break for the start. The index and the
  direction of a branch come from the distance stage. The polar angle comes
  from the pocket, and Q17 names it.
- Rounding of the coordinates before the compare. It moves the same problem
  to the limits of the rounding cells.
- A change of the other exact compares of the crate. This issue names the
  branch order only.

**Not covered.** A tolerance has a limit too. Two ends whose distances differ
by almost exactly `TIE_TOL` can still go to one side or the other. That is
not a symmetric pocket, and no fixture has it.

**Cost to change later.** Low. One function and its laws. No product path
calls the stage, and posting stays held.
