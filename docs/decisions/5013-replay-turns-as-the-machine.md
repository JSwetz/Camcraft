## #5013 - The replay turns the tool as the machine turns; the posted angles stay as they were

**What was decided.**

- Between two moves the replay draws the pose of the angles that the machine turns through (`crates/sim/src/sim_pose.rs`):

| Machine | Angles between two poses |
|---|---|
| With an A and B pair | The solved words of the pair (`Seg::rot`, #4500), a long turn too. The Fanuc and Doosan posts write these words. |
| No machine, or a lone A table | The letters nearest to the ones before: `[A, B]` or `[180 - A, B + 180]`, each by whole turns, with B kept where the tool stands along Y. The posts of a lone A table take the short way (`posts_a_turn_short`). |
| Any other (a B or a C without the pair, a lone A head) | The canonical letters, as before. Fanuc and Doosan write them as they come: `B-176.979` to `B178.588` is a turn of 355.6 degrees. |

- A rapid that states a pose turns in the replay, in the time of its rapid rate, because the posts write the angles on a G0 too. A rapid that states none keeps the pose.
- Each posted program stays the same, to the byte, and so does each verdict. So there is no staleness salt.
- No check loses a finding. Only the picture, the machine view, the readout and the time of the playback read the poses of the replay. The steel sweeps, the rapid and gouge laws, the stock removal and the stops of the simulator read the path. The time estimate of an operation has its own law and does not change.

**Known limits.** On `main` a rapid did not turn at all. The rest of this list is the same there.

- Where the view turns the work on a table, it turns it the short way (`play_turn`). A long turn of a table in the program is not shown there, with the pair or without it (a lone B table, B with a C table).
- The grbl and FluidNC posts wrap a lone A to -180..180 on the rapid between passes. The replay takes the short way.
- The other posts have their own choice of angles on a machine with the pair. The words and the time of the replay can differ from their program by a whole turn or by the other branch.
- Between two operations the program goes back to A0 B0. The replay keeps the lean.
- Inside one feed the turn and the way have two clocks, so the turn can end before the way.
- A machine with a C, or a lone A head, keeps the canonical letters. That is right for the Fanuc and Doosan posts. A post that chooses its own angles there can turn a shorter way.

**Why.**

- The letters of one direction are not unique. Two poses a few degrees apart over the pole have a B that differs by about 180, and the line between them swung the tool the long way.

**Dropped.**

- One walk that chooses other letters for the post, so that the program turns the short way too. The issue asks for the replay only. Independent checks found four times that a hold of main was lost: the laws did not read the joints, nor the first rapid of a program, nor the retract at its end with the head still tilted. A second branch in the program needs a proof for each motion that the post adds itself. With that proof the walk gained 13 of 996 sensitive jobs.
- The nearest letters on a machine with the pair, or with a B and no A: the picture would hide a long turn that the program makes.

**Cost to change.**

- Small and local: one module of the replay (`sim_pose.rs`) and its calls in `sim.rs`.
