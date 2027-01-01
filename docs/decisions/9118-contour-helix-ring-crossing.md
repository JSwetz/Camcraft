## #9118 - 2D Contour: helix orbits of two rings in one band keep clear of each other

**What was decided.** `emit_band` and `emit_band_avoid` first emit each band
with `main`'s exact site selection (`avoid_other = false`, empty `ring_spans`).
When a band has more than one inside ring and uses a helix entry or transition
(`may_helix_cross`), the emitter checks `verify::crossed_pairs` on the band's
emitted moves (`band_has_crossing`).

- If `main`'s band has zero crossed pairs, the emitter returns immediately and
  keeps `main`'s path unchanged.
- If `main`'s band has at least one crossed pair, the emitter retries the band
  from a saved snapshot with `avoid_other = true`. Each ring's move span is
  recorded in `ring_spans` and passed in `Engage`.
- During the retry, `contour_bore_helix::helix_onto`:
  1. When `s.opened` is true, reuses the exact orbit that this ring landed at
     `prev_z` (`ring_orbit`) if the disc clears `center`, the link to `e2`
     holds, turns fit, and flat feeds stay within one stepdown. The
     under-radius note uses `r + 1e-3 < p.helix_radius` so lattice rounding
     never emits a false note at the requested radius.
  2. Checks `other.is_empty() || below_stock` (`s.opened || from < stock_top - 1e-6`)
     before the radius loop. A lower level below the stock top never jumps to
     an unopened replacement site at any radius.
  3. On a top or fresh level where `main`'s site crosses `other` over
     `[top, bottom_z]`, searches `a.helix_radii` for a replacement site that
     closes on `e2` (or has `Lead::None` with a direct `links_to` path), clears
     `prior` and `other`, emits no `Plunge`, has no simulated crossing against
     `prior` or `b.moves()`, and passes `cand_safe_in_stock`.
- `accept_band_retry` (`contour_helix_retry.rs`) accepts the retried band only
  when it has zero crossed pairs (within the band and against `prior`), adds
  no extra `Plunge` moves, has no rapid into uncut stock, and keeps every
  cutting move (flat feeds, arcs, sloped feeds/helices/ramps/links, and
  plunges) within one stepdown of standing stock. There is no fallback for
  an unsafe `main` band: if `main` held the band and the retry cuts deeper
  than one stepdown or rapids into stock, `accept_band_retry` rejects the
  retry and `main`'s path (and refusal) stays.

**Saved-path staleness stamp.** No `crates/app` path stamp bump is needed.
Every band that had zero crossed pairs on `main` is preserved byte-for-byte, so
every previously valid and posting saved path is unchanged. A saved operation
whose `main` path had a `Crossing` warning was already held by the post gate
and must be regenerated before posting.

**Why.** Moving `main`'s helix site unconditionally on `orbit_crosses_prior`
changed thousands of `main`-clean jobs where emitted moves never crossed, which
could introduce a crossing with a later helix or change cleared stock on
avoid-item jobs. Triggering the retry only on bands whose actual emitted moves
cross guarantees zero regressions on `main`-clean jobs while still clearing
multi-ring helix crossings.

**Dropped.**

- Unconditional per-site avoidance on bands whose `main` moves do not cross.
- Moving to an unopened replacement site on a lower level below the stock top.
- Cloning the full `PathBuilder` per candidate trial inside `helix_onto`.

**Cost to change later.** Low: band-level retry wrapper in `contour.rs` and
`contour_avoid_emit.rs`, `ring_spans` and `ring` on `Engage`, and helper logic
in `contour_bore_helix.rs`.
