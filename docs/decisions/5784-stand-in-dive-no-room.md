## #5784 - An axial dive with no certified room is the stand-in dive warning

**Decided (unattended, the recommended option of the issue):** where a planar
ladder has no certified area (`cert == None`: a Slot as wide as the tool, or
any op that hands the ladder no area) and the selected entry is a Ramp, Helix
or Arc, the axial dive of a centre-cutting tool into the stock is now named
and marked like the substituted dive of #5730. `entry_warn::no_room_dive`
writes one note per dive ("no certified room for the selected entry; dived
axially at the pass start", a new tail of `STAND_IN_TAILS`) and calls
`mark_dive`, so `entry_warnings` returns the one advisory
`Warning::StandInDive` that counts the dives. It is called from the `None`
arm of `ladder_links::descend` (with the level's arm) and from the
fall-through of `ladder_links::pass_link` (with the selected entry). The
posted motion does not change; `kernel_slot_ramp.cl` gains only the notes.

A tool that is not centre-cutting keeps the refusal by name: `descend`
already writes `CENTER_CUT_REFUSAL` in the `None` arm, and the generators
return it through `approach::refusal`. The `pass_link` fall-through with no
certified area now writes the same refusal for a dive into solid, so the
refusal does not depend on the first level alone. Today the public
generators reach that fall-through only after the level descent has already
named the dive or refused the op (a Slot as wide as the tool has one pass for
each level), so unit pins in `ladder_links_tests.rs` drive it on hand-built
levels: two passes of one level with no certified area.

**Why:** a note alone let Verify return ok for a plunge the user did not ask
for (Prime Directive). The issue asks for a warning that names the plunge;
the #5730 warning already says "a stand-in axial plunge dives into the stock
at the plunge feed", so one warning class covers the dive with and without a
certified area (the brief: reuse the #6196 marker).

**Not marked:** a selected Plunge (Slot Plunge, Engrave, Trace, Chamfer keep
the default Plunge entry), a dive into a column that is already cut down to
that depth, and a start-side ladder's pass link (`cleared_links`, already
named by `plunge_into_stock`) or a flat Circular ring link (already marked
`ENTRY_STAND_IN_NOTE`).

**Bore:** a Bore always certifies its cutter-centre disk, so it does not
reach the `None` arm; a tight Bore ramps. The new test pins that a Bore with
Ramp or Helix posts no axial dive into the stock and that a tool that is not
centre-cutting is refused or does not dive.

**Dropped:** (1) a separate warning kind for "no certified room" - same
message and advice as `StandInDive`, a second class adds UI and MCP rows for
nothing. (2) Refusing the op for a centre-cutting tool - the dive is legal
for that tool and the issue's expected result is a warning. (3) Marking a
fall-through dive that has a certified area but no `solid_restart` - out of
this issue's scope (`cert == None`).

**Cost to change later:** small - one function in `entry_warn.rs`, two calls
in `ladder_links.rs`.
