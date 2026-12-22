## #1979 - Haas G154 P1-P99: a probe Set in a G154 setup stays refused, by name; report and stop posts

**What was already on main.** The issue body was written before #931 and
names a six-entry `WCS_SLOTS` list. That list is gone. #931 made a setup's
work offset a 1-based index (`setup_offsets`, stored pick 0..=254; the
project file writes `"work_offset": "7"` and up), and the setup's own post
bounds and names it (`workOffsetMax`, `workOffsetName`). The Setups page
lists `1..=max` of that post. An index the post cannot express is refused
by setup name, by the command (`SetSetupWorkOffset`) and by the post gate,
and is never read as G54. PR #5376 then raised `haas.cps` to
`workOffsetMax = 105` (G54-G59, then `G154 P1`-`P99`, the word on a line
of its own). In a probe result it refused only the **Set** path (a G10
write) when the result was measured in a G154 offset. Report and stop
(measure only) already posted there. So "a setup can select G154 P1-P99"
and "unsupported posts refuse it by name" were already met.

**Decided.** A probe Set measured in a G154 offset stays refused. The
refusal now names the operation, the measured `G154 Pn`, the G54-G59 offset
it would move, and what to do: set the probe to report and stop (measure
only), or use a setup in G54-G59. Report and stop in a G154 offset posts.
It is pinned for P1, P20, P21 and P99, in mm and in inch. No `#14001+`
register is read: report and stop reads no offset register, and nothing
else in the post would read one.

**Why not write the Set from the G154 registers.** A probe operation's
target is G54-G59 only (`set_wcs` 0..5 in the app; `FOUND SET` 0..5 in the
stream). With a G154 setup the target is therefore never the offset that
was measured. A Set would overwrite a G54-G59 offset, which may hold
another fixture's zero, with G154 Pn plus the deviation. G154 Pn would stay
uncorrected, and the program would go on cutting in it, with no word in
the program. A pre-review of the first head (which did exactly that) found
this. The conservative choice is the refusal.

**Source.** Haas Mill Operator's Manual 96-8000 rev Y (December 2009,
public): G154 p. 188 ("G110 to G129 refer to the same work offsets as G154
P1 through P20"); G10 p. 137-138 (`L2` `P1-P6` for G54-G59, `L20` `P1-P99`
for G154). `G154 P1`-`P20` are written as `G154 Pn`, not as their `G110`-
`G129` twins: one spelling per offset.

**Not built (the rest of #1979).** A probe Set that writes the G154 offset
it measured: `G10 L20 Pn` from `#14001 + 20 x (P - 1)` (manual p. 94-95 and
p. 138). It needs the probe operation's target to reach past G59: the
`set_wcs` domain (app validation, MCP schema, project file; #7132 fixed it
at 0..5), the stream's `FOUND SET`, and a bound per post with a refusal by
name in every other post that has a probe result. The read-back of a G154
program (it reads as "not checked") is also not built.

**Cost to change later.** One guard in `haas.cps` `onProbeResult`. The
pins are in `crates/post/tests/script_wcs/haas_g154_probe.rs` and in the
app pin `a_haas_setup_picks_g154_p1_to_p99_and_refuses_past_p99_by_name`.
