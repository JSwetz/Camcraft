## #8033 - Rotary Flow's stepdown keeps the spiral link styles

**Decided.** A radial stepdown (#7470) works with the **Spiral** and
**Spiral lap** link styles. Each level is the whole finishing curve, held
outside the level's floor, with no lift inside it. The levels join on the
raised clearance cylinder, as the Lift ladder's do. This reverses two items
of #7470: the refusal "a stepdown needs the Lift link style", and the
dropped "a spiral style on the roughing levels".

#7470 refused the spiral because its passes cannot be cut into spans that
skip air. They do not need to be. Feeding through ground with no stock left
is safe; it only costs time. So the spiral stays whole.

- **The level law is #7470's.** Level `k` holds each ball centre outside
  `F_k + r`. The last level holds nothing: it is the finishing spiral, chord
  for chord. Every level is the same curve, so over each of its stations the
  level above left at most `max(part + s, F_(k-1))`, and level `k` cuts at
  most one stepdown below that, **at its stations**.
- **Where the curve dives down a wall, the law holds at the stations, not
  at the ball's side (narrowed after the pre-review).** The finishing
  spiral climbs a groove wall radially, at one azimuth. Each level dives
  one stepdown deeper there than the level above, and a deeper ball sweeps
  a wider angle: its side reaches stock that no ball above it reached.
  Measured on an independent stock model (radial height field, the real
  ball swept along every move) on a 3 mm ring groove, d2.5 ball, 1 mm
  stepdown:

  | Link | Core, worst level | Side, worst level | Lift, same groove |
  |---|---|---|---|
  | Spiral | 1.058 mm | 2.56 mm | 1.0007 mm |
  | Spiral lap | 1.130 mm | 2.68 mm | 1.0007 mm |

  The excess is on the two deepest levels only, in thin slivers (about
  0.1 mm wide) along the wall, within ±4° of the dive. The part is never
  touched: every level is still proved against the part grown by the stock
  to leave. At a 0.65 mm stepdown: core 0.694 / 0.750 mm, side 2.56 mm.
  - **Chosen: narrow the claim and say it where the user looks.** A level
    that dives under the level above's hold gets a note ("... dives
    radially down a wall at N place(s), deeper than the level above ...;
    there the ball's side may meet more than one stepdown ..."). The GUI
    shows it as an advisory **warning** (second pre-review), as it shows
    the 2D first-level engagement note and the skipped-levels note, and as
    `PlungeTooDeep` (#3679) treats a cut deeper than the stated stepdown:
    the operation shows Review, its page's status lines and its Issues row
    name the level, and the post is not held. The guide and the Passes
    page say it too.
  - **The count is conservative, on purpose.** It reads the curve only:
    a run of chords at least 70 % radial that goes under the level above's
    hold, whatever the lean. Whether the side then meets more than one
    stepdown depends on the stock that stands beside the dive, which the
    kernel does not model per level. On the second pre-review's shapes
    (d2.5 ball, 1 mm step) it named every level that went over, and also
    levels that did not: a step shoulder and a 6 mm groove (L1-L3 named,
    L3 over), a steep V groove with Spiral lap (L1-L4 named, none over).
    A tighter count needs the same per-level stock model as a true bound;
    until then the warning says "may". A pin on the same stock model
    holds the round bar and the oval to one stepdown at core and side with
    no note, and the groove to the measured worst case, only on noted
    levels.
  - **Why not make it true.** A hold that reads only the radius cannot
    bound the side of a dive: the reach that grows is angular, and it
    depends on how much stock stands beside the dive, which the radius
    hold does not know. Bounding it needs a stock model per level, carved
    by each level as it is cut. The Lift ladder has none either; it is
    bounded only because its passes are rings that sweep every azimuth.
    Refusing every curve that dives would refuse the spiral on any part
    with a shoulder or a groove, which is what the user asked to keep. The
    finishing spiral with no stepdown makes the same dive in one go, full
    depth, so a stepdown never makes a dive's load worse.
  - Possible follow-up, not filed: carve a per-level stock model (#7511's
    field) and hold a dive to the level above's footprint.
- **The chords are held too (`Air::hold_wind`).** #7470's hold moves
  stations only. The finishing curve's chords are as long as the part's skin
  allows. On a hex bar picked by its corners, one chord crosses a whole
  flat: both of its ends can stand outside the floor while its middle passes
  well under it. A chord that passes under `F_k + r` by more than the chord
  budget (`min(0.01 mm, tolerance)`) is halved on the finishing curve's own
  chord, and its middle is held, until none does.
  - The Lift ladder does not do this. It accepts the sag of the chords
    between its held stations. This change leaves the Lift program as it is,
    bit for bit. Bringing the chord hold to Lift is a possible follow-up,
    not filed.
- **No arc.** The spiral's arc fit (#5584) runs after the hold. It groups
  stations of one radius to a quarter of the budget, so an arc cannot span
  the place where the hold starts or ends (pinned on the fit). In practice no
  arc is written: the radial pose turns on every move, and #6324 writes
  straight chords wherever the pose turns.
- **Edge rings (#7388)** are part of the finishing curve, so every level has
  them, held like the rest.
- **Air is left off only at the two ends (`Air::trim`).** The curve starts at
  its first cut and stops after its last. A level that cuts nothing is
  dropped, as before. The tests are #7470's and #7574's, with one more
  condition on the retrace test: the chord itself, not only its ends, must
  stand outside the level above's floor (within the budget). Otherwise the
  level above halved that chord and rode outside it, and there is stock left
  under it.
  - Why such a chord is the level above's own, bit for bit: the midpoints
    come from the finishing curve, so they are the same points on every
    level. Raising the floor by one stepdown raises any held chord's nearest
    approach by at most one stepdown, so each chord that a level halves, the
    level above halves too.
- **What it costs is said.** Each level's note gives how many of its moves,
  and how many millimetres, feed where no stock is left.
- **Spiral lap and open pairs.** The seam ramps are planned once with the
  passes and held by the same law, so a run of joined passes is one curve. A
  seam that no ramp can certify takes the Lift hop and is named, as it does
  with no stepdown.
- **Planned once.** The finishing curve is planned once for all levels, in
  #7573's memo. Its key now says whether it holds passes or a spiral.
- **The proofs are unchanged.** Each level is proved with the ball grown by
  the stock to leave, and the joined program with the real ball against the
  bare part. A hold that pushes the ball into an undercut is refused there.
- **The rotary axis** turns one way through a level on a full band. Every
  level turns the same way, so climb stays climb, and the angle keeps
  growing from level to level: about `n` times the finishing spiral's turns.
  A posted A word grows with it.
- **Limited C stays refused by name.** A level is still a whole spiral with
  no clear point inside it to unwind at.
- **Lean, lag, lateral shift and stock to leave** work unchanged. Under a
  lead or a lag the retrace test is the move-for-move match of #7574.
- **Tangential leads** (#6762) are a kernel option that the operation does not
  offer yet. A level writes one lead-in and one lead-out, proved against the
  part, as a Lift level does. As there, the lead's own arc is not judged
  against the stock that the levels above left. #7538 (open) brings the option to
  the operation and refuses it with a stepdown, for every link style.

**Measured** in the kernel suite (d4 ball, 1 mm stepover, 1 mm stepdown,
0.3 mm to leave, 400 mm/min; feed time only, rapids apart):

| Bar | Link | Levels | Moves | Plunges | Feed time | Rapid |
|---|---|---|---|---|---|---|
| Round, R 7 in R 10.5 | Lift | 4 | 2775 | 28 | 4.94 min | 42 mm |
| | Spiral | 4 | 3087 | 4 | 4.31 min | 18 mm |
| | Spiral lap | 4 | 3087 | 4 | 3.86 min | 18 mm |
| Oval, 10 x 6 in R 10.5 | Lift | 5 | 3223 | 45 | 4.12 min | 723 mm |
| | Spiral | 5 | 5263 | 5 | 4.28 min | 61 mm |
| | Spiral lap | 5 | 4683 | 5 | 3.63 min | 61 mm |

The Spiral turns two edge rings a level that Lift does not. On the oval the
last level feeds 249 of its 304 mm where no stock is left. On a longer or
flatter part the share grows, and Lift can be the shorter program.

**Dropped.**
- Lifting over long air inside a spiral level. It is the Lift style again,
  and the user asked to keep the spiral.
- Riding the air faster than the cutting feed. The kernel has one cutting
  feed for a pass; a feed that depends on the air test would put a wrong air
  read into the cut at a high feed.
- Turning every other level the other way, to wind the rotary axis back. The
  spiral of the other hand cuts the other sense, or enters on the other
  edge. Neither is what the finishing spiral does.
- Rotary Guided. It refuses its own no-lift style with a stepdown. The same
  law fits a style whose curve stays down, but its passes run along the part
  with their own air splits and keep-outs, so it needs its own proof. Not
  changed here.

**Cost to change later.** `rotary_ladder_wind` holds the law and reads no
Rotary Flow parameters. `rotary_flow_wind` composes it. The file format, the
parameters and the Lift ladder are not touched.
