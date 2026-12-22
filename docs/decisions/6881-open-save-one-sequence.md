## #6881 - Open and Save: one app sequence for the window, MCP, scripts and the CLI

**What was decided.** `crates/app/src/project/document_io.rs` holds the one
open and the one save of a project document:

- `load_document_path` / `load_document_text` read a project into a fresh
  world in isolation (the file is stamped before the read, #3608). A refused
  read touches nothing.
- `install_document` makes it the document: the old document's named
  entities are released, the history
  is cleared (it starts clean), the file, stamp and a cleared read-only mark
  follow, and the kept-answer memos are pruned (#6629).
- `save_document` refuses a file open read-only (#3609) and the document's
  own file changed on disk unless `overwrite` (#3608), rebases relative
  model links (#3691), then marks the history clean, stamps the file, makes
  it the document's file and ends read-only.

A front end lends its fields as `DocumentSlots` (world, history, path,
read-only, stamp). The window (`open_project_path`, `open_project_bytes`,
`save_project_path`) and the script verbs `cam.load` / `cam.save` (which the
MCP tools `open_project` / `save_project` and the CLI's `script` and
`process` run) call these functions. Each front end keeps only its prompt
and its wording: the window's Overwrite prompt and "(File > Save As)" hint,
a script's `overwrite: true` text, and the window's own view state.

**Why.** The same steps were written twice (`state.rs`/`state_save.rs` and
`script/api.rs`) and had drifted: the script open did not release the old
document's named entities or carry preferences, and the script save did
not mark the history clean.

**Behaviour changes, all toward the window's law.** A script or MCP save
now marks the history clean. The theme and colour vision are the
session's (#6893), not the document's, so no open carries them. In `cam.save` a bad `overwrite` option is now refused before
the read-only check, so a call with both faults names the option first.
In the window, a read-only refusal now uses up a pending Overwrite answer
(it cannot be pending then: the prompt only follows a changed-on-disk
refusal, which comes after the read-only check).

**Dropped.** A trait over the front ends (more code than a borrowed struct
of five fields). Opening the live MCP seam's `open_project`: it stays
refused, because only the window has the unsaved-changes prompt.

**Overlap with #6943 (#6880).** That PR adds `world::carry_preferences`
and makes File > New call `reset_for_open(World)`. Here `reset_for_open`
takes a `LoadedDocument` and `install_document` carries the preferences
itself. Whichever merges second makes New go through the same install (or
uses `carry_preferences` inside `install_document`); a small, local merge.

**Cost to change later.** Low: the five-field borrow is the whole seam.

**The merge with main, 2026-12-18.** Main moved on since the last merge:
the user's preferences (theme, colour vision) live in the session now
(`app::prefs::SessionPrefs`), `world::carry_preferences` is gone, and
`world::blank_document()` takes no previous world. The refresh joins the
two designs the way the overlap note above recommended - New goes through
the same install: the NewDocument arm keeps `LoadedDocument::blank()` and
`reset_for_open(LoadedDocument)`, and `install_document` drops its
`carry_preferences` call (there is nothing to carry between worlds: the
preferences are the session's, #6893) and keeps the swap, the named-entity
release, the clean history and the file/stamp law. `LoadedDocument::blank`
loses its `prev` argument with the function it fed. Dropped: keeping main's
`reset_for_open(World)` and re-adding a carry inside it - it would undo
this issue's one-open sequence for one call that no longer has work.

The same join reached one branch test: `crates/app/tests/mcp_open/
document_io.rs` called `theme_set` / `color_vision_set` / `theme_of` /
`color_vision_of` with the document world (the old carrier). The gate's
first build of the refresh failed on it (4 type errors in the `mcp` test
target), so the test now keeps its preferences in a `SessionPrefs` beside
the document, as main's window and main's own pins (`view_prefs`,
`project_roundtrip`) do; the asserted property is unchanged - the user's
theme and colour vision are the session's and survive an open.

**Review of `ab87371f3` (BLOCKER).** An agent attached to the window (the
live seam, `answer_live_with`) runs `save_project` on the window's own
history, but the window keeps its own file: it does not take the agent's
new path. With the new clean mark, an agent's save to another file left the
window clean while the window's file was not written, so Close, New, Open
and Quit did not ask. The live seam now gives the history its saved point
back when the call ends on another file than the window's (a copy for the
window). Considered and dropped: giving the new path, stamp and read-only
mark back to the window as Save As does; an agent's call does not move the
window to another file without the user. Pin
`an_agent_save_to_another_file_leaves_the_window_dirty_and_over_its_own_file_clean`.
