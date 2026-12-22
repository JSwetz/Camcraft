## #8068 - A surface link's steep descent runs at the plunge feed

**What was decided.**

- A segment of a 3D Finish surface link (`finishing3d::certify_links`, #5837)
  that goes down steeper than 45 degrees runs at the least of the cutting feed
  and the plunge feed. Each other segment keeps the cutting feed.
- Every steep descent of a link is slowed, also one that only follows a steep
  flank. The rule does not ask the stock reading.
- Only the feed moves. The position, kind and order of each move are unchanged.
- The rule is in the one place that lays these links, so it covers each 3D
  Finish pattern: raster rows, rings and the curve patterns.

**Why.** A link rides just over the stock that the earlier operations left. At
its end it drops to the next cut on the model, and that drop goes into standing
stock. It ran at the cutting feed: on the issue's part, 57 drops of 1.55 mm at
83 degrees from flat, at 1500 mm/min with a plunge feed of 300. Before #5837
the same ends were plunges at the plunge feed. The ramp law of the raster
already reads a steeper descent as a plunge (`march::diagonal_ok`), and 45
degrees is its default angle and the raster's own split.

**Considered and dropped.**

- Slow only a descent into standing stock. The prior grid gives a height at a
  point, not a proof over the segment, so a wrong reading would leave a plunge
  at the cutting feed. The cost of the simple rule was measured (see the PR).
- Read the operation's `ramp_angle`. It belongs to the "Ramp between lines"
  option, and the page hides it while that option is off, so a stored number
  that nobody sees would set this feed. A maintainer may prefer it.
- Lay the link without the drop (a ramp into the stock). It moves the path and
  needs its own proof.
- Use the plunge feed as it stands, also over the cutting feed (#7498 does so
  for the ladder's vertical feeds). This segment ran at the cutting feed, so a
  higher plunge feed would speed it up in stock.

**Stale caches (the #3704 law).** The 3D Finish salt in `finish_links.rs`
moves, so 3D Finish caches read Stale once. No other kind's stamp moves.

**Cost to change.** Low: `segment_feed` in `certified_links.rs`, the salt, and
the `3d/rough-finish` example.
