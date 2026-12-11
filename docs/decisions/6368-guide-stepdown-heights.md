## #6368 - Guide: Stepdown under Heights, roadmap places for #6365-#6372

**Decided:** The Face recipe names Cut Z, the Stage down to Cut Z check box
(under Levels), Top Z (first cut level) and Stepdown, all on Heights. The
Pocket recipe names Bottom Z and Stepdown (under Levels) on Heights.
Stepover and Stock to leave stay on Passes. Each name was checked in
`mill2d_page.rs` and `mill2d_pocket_page.rs`.

Roadmap places (workflow-ui): #6366 in m2 (user-blocking bug), #6368 in m5
(guide), #6365, #6367, #6369-#6372 in m4 (quality). #6367 has `area:2d` and
`area:ui`; it goes to workflow-ui because the work is the Face UI.

**Dropped:** pathkernel-2d for #6367 (the change is in the page, not the kernel).
