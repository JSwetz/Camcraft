## #6441 - Cached path label on the heights key; the band sub line wraps

**Decided.** (1) The viewport heights key (the existing height legend)
gets one more line, "Cached path · regenerate", while a shown operation
draws a cache that is not current. "Shown" is the rule that draws the path
(`path_shown`: eye, setup, selected or Show all toolpaths). "Not current"
is a Stale status, or a Failed status that still has a cached path (the old
path stays on screen after a failed run). The line ends when a regeneration
lands and the stamp matches again; a failed run does not end it. (2) The
band's sub line (the stale reason) sat in a scroll area inside
`ui.horizontal`. That row is one line high, so the scroll area showed one
line. It now sits in a frame with a left margin, so the text wraps in the
room below the word row and scrolls only past the existing cap.

**Why.** The issue asks for both. The label is the state word and the
action only; the reason stays in the Issues card (#6176). Keeping the label
inside the existing card adds no new overlay to place.

**Dropped.** A separate overlay for the case with no open operation: the
card is drawn only for an open operation, so a stale path with no open
operation shows no label (the tree badge and the bottom bar still show it).
A cache of the stale set, keyed on `doc_version` (tried, then dropped): the
frame-cost rule in `crates/ui/AGENTS.md` forbids `doc_version` alone as a key.
A revision bumped by the writer of the status (option 1) was dropped too: the
op stamp reads the tool, source, params, setup, stock, units, area controls
and the placement and geometry of every picked entity, so no single writer
revision exists, and one missed component would leave a wrong label. The
label now reads the status the way the Browser row does (`status_of` each
frame, no list built, no sort), and only for a path that is shown, so a
hidden or unshown operation costs nothing. This is the same accepted cost as
the Browser row and `frame_memo`'s stamp read.

**Cost to change.** Low: one function in `path_overlay.rs` and one line in
`heights_key.rs`.
