## #7511 - Rotary Flow stepdown: the cuts of earlier operations of the setup are air

**Decided.** Rotary Flow's stepdown lowers its stock envelope (#7574) by
what the earlier milling operations of the same setup surely removed. With
no such operation the program is the same, byte for byte.

- **Where the stock comes from.** Not from the rest grid: that grid has
  vertical columns and refuses a posed move, and an indexed rough is posed.
  The generate reads the cached paths and tools of the operations ahead (the
  walk `rest::ahead` that every other reader of the program ahead uses) and
  the kernel carves its own radial envelope with them
  (`rotary_ladder_carve`). The job carries them on its planner record, as the
  V2 contour's wall passes do (#7774).
- **The proof of a lowered cell.** A cell goes from `m` to `m'` only when
  one motion of one tool held the whole part of the cell between the two
  radii.
  - A cutting part (end mill, bull nose, ball nose, tip to flute length) is
    convex. Moved along a line without turning, it sweeps a convex volume.
  - The part of the cell between the radii lies in the hull of eight points
    (its four edge lines at `m'` and at `m / cos(half the cell)`). All eight
    in one sweep prove the cell.
  - Two motions never join to prove one cell.
  - The rows of cells run on the generation's part threads (#4444); the
    result is the same on one thread.
- **What does not count.** In doubt nothing is lowered and the move is cut.
  - The tool is read 0.03 mm smaller on every side (three arc-fit budgets:
    the chord of an arc, the post's arc fit, its rounding).
  - A move that turns the tool, states a C angle, or does not start where
    the last one ended counts only with the tool standing at its known ends.
    So no assumption is made about how the machine's axes interpolate.
    A standing tool nearer than an eighth of its radius and a degree to the
    last one read is left out (less removed, never more). 172800 turning
    moves carve in under 1 s, where they took 60 s.
  - Rapids, shanks, holders, and moves before the first known pose.
  - Hole cycles, turning, a part held in the spindle, an indexable cutter
    (lead angle and seats), every other tool kind, a path with a
    controller-compensated stretch (the operator's register moves the wall).
  - A suppressed operation.
  - A member of a pattern folder (#3012), as the earlier operation or as
    the stepdown: the post writes copies at other places, and the copy at
    the cached place can be switched off.
  - Nothing at all when the program asks the control to smooth or blend
    the path (`rest/posted_exact.rs`), read for the active setup (the
    program posts with its post and options) and for the reader's own
    setup (a file per setup posts with that one's):
    - the #616 flag `smoothing` on, for every kind. Same rule as
      `exact_ride` ("smoothing lets the control leave the ride"). Keyed on
      the flag, not on the kind: the Doosan DNM post arms `G5.1 Q1 R5` for
      every section under the flag, a Face included;
    - Fanuc with the script option `aiContourControl` (`G05.1 Q1 R<level>`
      at every operation, no tolerance word); any post with an option
      `smoothing` or `Smoothing` (Doosan DNM arms its AICC on it);
    - LinuxCNC unless `pathControl` is `exact`: its header writes
      `G64 P<blendTolerance>` (default 0.025 mm, up to 5 mm);
    - Tormach PathPilot (`G64 P0.001` inch, 0.0254 mm, every header),
      Mach3 and Mach4 (a bare `G64`, no tolerance), TinyG (`G64`, which its
      firmware is said to run exact; not provable from the script);
    - a post script file, an edited copy of a shipped post, a renamed
      post, and every post not named in `posted_exact::EXACT`.
    The LinuxCNC and Tormach tolerances are not taken off the tool: the
    0.03 mm margin is spent on the chord, the arc fit and the rounding.
    What was checked: each built-in mill post script was read for `G64`,
    `G61`, `G5.1`/`G05.1`, `G187`, `CYCLE832`, `CYCL DEF 32`, `G62` and its
    smoothing options. Haas, Siemens 840D and 810M, Heidenhain (ISO and
    Klartext), Mazak, grblHAL, Grbl 1.1, FluidNC, Makera Carvera, RichAuto
    and Centroid CNC12 Mill write none of them unless the #616 flag asks.
    These inputs (each setup's flag, post and script options) are in the
    stepdown's term.
  - **Judged again at post time.** A post or options can be chosen when
    posting (`cam.post({cps, options})`, `camcraft-cli process --cps` and
    `--post-option`), which the planning never saw. At the one place where
    every post merges its options (`posting::program_options_for_script`),
    after `exact_ride::posted` and on its pattern, the same rule judges the
    script that runs, known by its text (`posting::shipped_post`: a file
    whose text is a shipped post's is that post; an edited copy is not on
    the list), and the merged options. If they blend and a Rotary Flow
    stepdown of a setup on that machine read earlier cuts, the post is
    refused, naming the stepdown. Refused, not planned again without the
    reads: the post does not generate (a Stale operation is refused, never
    regenerated), and `exact_ride` refuses the same way. The stepdowns
    judged are those of every setup on the output's machine: an output
    holds one machine's setups, so none is missed; two setups on one
    machine with different posts can be refused together (safe side).
    The shipped posts are the posts folder as installed (#2282); editing
    that folder in place is trusted as `exact_ride` trusts it.
  - Anything ahead of the last probe that sets a work offset (`set_wcs`):
    the control moves the frame there, and the earlier cut with it. A
    suppressed probe is not posted, so it does not count.
- **Other ways a posted path leaves its cache, checked.**
  - The post's arc fit moves an arc centre by at most two output steps, and
    rounding is one step: inside the 0.03 mm margin.
  - The five-axis post subdivides only moves that turn the tool or the
    table; those are read at their ends only.
  - A rotated work offset posted to the control (G68 / ROT) is a rigid move
    of every operation of the setup alike.
  - Feed limits and feed sharing change no position.
  - Tool length and wear registers on the control are the operator's, as
    for every cached path the program and verify read. Wear on the radius
    only acts under control compensation, which is not read.
  - What the control does by its own settings, with no word in the
    program (a Haas default G187, a Fanuc parameter, a Heidenhain cycle 32
    left from an earlier program), is the operator's too. So is an M code
    a builder puts in `programStartLines`: `post/program_lines.rs` lets any
    M code through, and a macro may switch the control's smoothing on. The
    option is in the stepdown's term with the other script options.
    **The code takes option 1**: control-side blending is the operator's
    setting, as `exact_ride` (which refuses only program words) and the
    wear and length registers have it; the stepdown reads nothing only
    where the program itself asks for blending. The guide tells the
    operator to turn such a default off, or not to use a stepdown behind
    earlier operations. Open for the maintainer: option 2 would read
    earlier cuts only on a machine file that states exact path control.
  - A tool is read by its numbers (diameter, corner, flute length), as every
    law reads it ("numbers define the cutting head"), not by a drawn cutter.
- **The reading tool.** The air test of #7574 is unchanged: the whole swept
  tool (ball, flute, shank, holder) with its pose drift against the envelope.
- **A floor for the flutes.** No cell is read more than (flute length x cos
  of the lean - stepdown) under the setup's stock. Verify's radial field
  starts from the setup's stock and does not know the earlier operation. A
  level that starts deeper than the flutes would be named a shank strike on
  stock that is gone. Nothing in verify is changed.
- **Staleness.**
  - The reader's stamp holds, beside the program-ahead term it already had,
    each operation it reads: its path (tips), the poses of the path (tool
    axis and C angle, `path_sig::poses`, stored with the cache beside the
    path signature), radius, corner and flute length; and the active and
    the reader's setups' smoothing flag, post and post script options. The path signature itself is left as it is, so no
    stored rest digest changes.
  - Generated again to another path or other poses, moved behind,
    suppressed, deleted, a tool of another flute length or corner, or
    the smoothing flag, the post or its options changed: the stepdown is
    Stale, and the post refuses
    a Stale operation.
  - Edited and not generated: that operation is Stale and holds the post.
  - Never generated: it has no path, so nothing is skipped for it. Its first
    generation makes the stepdown Stale.
  - A stepdown that was generated behind a cutting operation before this
    change reads Stale once. Its old program is safe; it only cuts more air.
- **Nothing left to cut.** Where the earlier operations left nothing for the
  finishing level, the stepdown is planned as if they had cut nothing, and a
  note says so. A refusal would break documents that generate today.
- **`AirSpec` keeps its fields.** The carve changes the envelope that
  `StockRead` holds. Rotary Guided and the open Rotary Parallel pull requests
  hand in no envelope, so nothing changes for them.

**Dropped.**
- The rest grid or the voxel field as the source: a cell read at its centre
  is no upper bound, and the sure column grid refuses posed moves.
- Verify's radial field: it carves at cell centres along sampled poses.
- Crediting the sweep of a turning move with a drift bound: it assumes how
  the controller interpolates. The ends are exact on every machine.
- Verify starting from the earlier operations' cuts: that changes a guard,
  and needs its own proof.

**Not covered (stays on #7511).** Rotary Guided and Rotary Parallel; the
levels of the operation itself read as removed volume (they are matched
move for move, #7470 and #7574); box and hex flats (#7574); hole cycles and
turning ahead; an air read deeper than the flutes.

**Cost to change later.** Low: one kernel file, one app reader, one call each.
