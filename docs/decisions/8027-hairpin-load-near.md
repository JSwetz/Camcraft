## #8027 - The hairpin load reading stops at the first near path

**Decided.**

- `load::over` reads the newest paths first: the earlier moves of this
  stroke, newest first, then the strokes of the earlier fronts, newest
  first.
- It stops at the first path within one step (`NEAR_SHARE` in
  `crates/pathkernel/src/hairpin/load.rs`). That distance is at least the
  true nearest, so the next point is only sooner. One step is inside both
  depth limits (1.25 steps for a cut, 2 steps for a turn), so a point where
  the reading stops is inside its limit.
- A path beyond one step does not stop the scan. A point that every path
  misses is still refused.

**Why.**

- The reading of #8005 asks every earlier arc at every point. A small step
  makes more points and more arcs. The review of #8011
  (https://github.com/NeoTech/Camcraft/pull/8011#discussion_r5005831188)
  measured the slowdown on another run: square 110 mm, tool R4, leave 0.2,
  step 0.4, cap 20, from 0.24 s to 4.03 s; square 60 mm at step 0.1, from
  0.17 s to 20.3 s; control 4, from 0.44 s to 1.44 s.
- No product path calls the stage. On the three cases below, the plan is
  accepted or refused by the same name as the reading on main.

**Times** (this machine, debug, `hairpin` only, after the field is built;
2026-12-21). The squares are convex, tool radius 4, leave 0.2, first front
12. Control 4 is the law fixture at step 1.6. This is not the reviewer's
recipe timing.

| Case | Fronts | Main | This reading | Verdict |
|---|---|---|---|---|
| control 4, step 1.6 | 41 | 6.670 s | 0.714 s | planned |
| square 110 mm, step 0.4 | 150 | 1.091 s | 0.375 s | planned |
| square 60 mm, step 0.1 | 245 | 6.173 s | 3.010 s | `HAIRPIN_NO_ROOM` |

**Dropped.**

- Stopping at the first path inside the limit, as the reading before #8005
  did. A path just inside the limit makes the next step tiny, so the
  reading stays slow when a nearer path comes later.

**Cost to change later.** Low. One scan in `load.rs`, its test, and this
file.
