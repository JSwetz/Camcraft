## #8866 - 3D rest roughing Arc entry rapid margin and helix lift pin

**What was decided:**

- Keep the standing-stock lift in `probe_helix` (`crates/motion/src/machining3d/descent_place.rs`) and pin it with a unit test (`rest_standing_tests::a_helix_descent_lifts_its_start_over_standing_stock`) that goes red when `from_z` is mutated to `z0`.
- Harden `try_push_arc` (`crates/motion/src/machining3d/descent_retry.rs`) so that pass restarts (`a.restart`) and stock standing right at `z0` (`top > z0 - 1e-6`) route through `traverse` + `rapid_to_descent(..., true)` + `push_vertical_arc`, keeping the `plunge_height` rapid margin just as `push_zig_at`, `push_diag_ramp_at`, and `push_helix` do.
- Update `rest_thin_sliver::adaptive_rough_then_rest_pocket_does_not_rapid_or_plunge_deep_into_corner` to verify `rest` alone under its 6.35 mm tool and re-read dives and plunges against the conservative sure prior grid of the 12.7 mm rough (`acquit_by_prior` and `acquit_plunge_by_prior`), matching `crates/app::operation::prior_reread::acquit_dives`, and add `Adaptive + Arc` and `OffsetRings + Arc` at optimal load 0.3 to the pin.

**Why:**

- The `RapidInStock` findings at `(10.865, 4.217, Z18.0)` (Adaptive, stepdown 1.0, load 0.3, Arc) and `(10.865, 4.025, Z18.5)` (OffsetRings, stepdown 1.5, load 0.3, Arc) were false positives of the test harness concatenating the 12.7 mm rough toolpath and the 6.35 mm rest toolpath under a single 6.35 mm `ToolGeom` without `acquit_by_prior`. Both the true 12.7 mm rough (`r = 6.35`) and the conservative sure prior grid (`r_sure = 6.35 - 0.5 / sqrt(2)`) leave `Z = 15.300` across the entire 6.35 mm disc at both positions, so those rapids end 2.7 to 3.2 mm in open air.
- In `probe_helix`, when a lower level (`prev_cut` below standing stock) enters a region where stock still stands above `z0`, `from_z = standing(...)` prevents the helix from rapiding into uncut stock.

**Considered and dropped:**

- Removing the lift in `probe_helix`. Dropped because a lower level entering uncut standing stock with `Entry3D::Helix` needs the lift to avoid rapiding into stock.
- Making `try_push_arc` stand down on all `Entry3D::Arc` rest entries. Dropped because the reported arc starts sit in open air cleared by the roughing tool and pass the real app's sure-prior verification.

**Cost to change:** Low. The `try_push_arc` rapid-margin guard is localized to `descent_retry.rs` and the pins are isolated in `rest_standing_tests.rs` and `rest_thin_sliver.rs`.
