## #4556 - Path kernel: cleared ground is read at the depth of the move

**Decided.** A stay-down link, the approach from the air, a lead-out and
a cleared-column entry feed at one depth. Each of them now counts as
cleared ground only the runs of a made cut whose points are all at that
depth or deeper (`Cut::runs_at`, within `KERNEL_TOL`). The way back along
the cut just made holds only when all of that cut is at the depth of the
hop (`Cut::all_at`). A link to a cut that starts at another depth lifts
with the new named reason `DEPTH_STEP`. The crossing law stays in the
plane. Stay-down paths and leads carry no depth, so a cleared column
counts them only when each made cut of the level is at the entry depth or
deeper.

**Why.** After a helix guide cut, the upper turns cleared the stock only
down to one pitch above the bottom. A link or a lead-out at the bottom
over those turns cut up to one pitch of stock with the full tool, and no
proof measured it. The issue allows a lift or a measured engagement. A
lift is the safe side and needs no new load model; a flat bottom pass
(a ring at the bottom of the helix) gives the link its cleared ground
again, so the common Bore and circular plans keep their stay-down links.

**Dropped.** A measured engagement of the hop against the load limit:
it needs the stock height under each sample, which the link stage does
not hold. The interpolated depth at the nearest point of a segment: a
segment with a shallower end is left out instead, which is safe and
simpler. A depth on the stay-down paths of `Level`: a wider API change
for a case that the flat-cut rule already covers.

**On main (port, 2026-12-22).** The side commit `281f3ac99b` also taught
`cleared_of` and `entry_in_level` this rule. Those helpers are not on
main: a cleared column now takes the region the caller passes. This port
does not change that path. The link proof, the approach from the air and
the lead-out read depth as this decision says.

**Cost to change later.** Low. The rule is in one helper of `Cut`; a
measured engagement can replace the lift in `Proof::chord` without a
change of the callers.
