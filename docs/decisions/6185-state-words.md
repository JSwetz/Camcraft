## #6185 - state words on rows and bands, reasons in the Issues card

**Decided (owner, on #6176: comments 7513185766, 7513967657, 7532441756).**
Rows only say that something is blocked. All real error messages go in the
Issues card. A Fixture row shows only "box only". The Stale band shows only
"Stale". The Issues pill has a hover tooltip with the Issues-card text. A
refusal toast may carry one short reason line.

**Decided (owner, #6176 comment 7513967657, answer 3: "Show only
'stale'").** The Stale band and the status line show the word "Stale" only.
The facts ("N moves cached, not current", the warning count) are in the
Stale row of the Issues card, with the reason, and so in the pill tooltip.

**Decided by the worker (unattended):**

- A fixture judged by its box gets a Note row in the Issues card with the
  reason (`MeshState::detail()`) and a new fix, `Fix::ShowFixture`, that
  selects the fixture. Dropped: a new card section for fixtures (one more
  list to keep in step with the rows).
- The tooltip is a click-through overlay node on the Issues pill
  (`workspace/issues_tip.rs`). Its text is the cause of each card row, one to
  a line, and the AccessKit description carries the same text, so keyboard
  focus shows it. Dropped: a second text source for the tooltip.
- The Fixtures page line says "Collision: box only" (the word). The reason is
  in the Issues card.
- The Stale band no longer holds its warning and struck-fixture lines. They
  follow the cause in the card's Stale row.
- The pill tooltip stops at 8 lines ("...and N more") and wraps at a fixed
  width. The AccessKit description keeps the whole text.
- A fixture judged by its box is a Note row, so the pill no longer reads "No
  issues" while such a fixture stands.

**Cost to change later:** small. The words are in `MeshState::label()` and
the band sub line. The reasons are in `issues_card/rows.rs`.

## Part 2: chip, machine row, trunnion and rotary pages

Owner rules: #6176 comments 7513185766, 7513967657, 7532441756 (state words
on rows, bands and pages; reasons only in the Issues card).

- **Chosen:** the Properties chip says "Blocked", "Failed", "Post refused
  - count", "Review" or "Stale" with no tooltip text. "Stale" is the word of
  the band. The operation rows of the card already hold the blocked, failure,
  refusal and stale reasons, so nothing is lost there.
- **Chosen:** the machine library row says "- refused". The card has no row
  for a refused file in the library list.
  **Decided:** by the UI owner's rule "viewing is not an issue"
  (`Camcraft-notes/tools/ui-brief.md`), and because #6300
  (`machine_reasons::rows`) already reports the machine in use. A refused file
  that is only listed raises no issue; its reasons show when it is the machine
  in use.
  **Dropped:** a Note row in the card for each refused file of the library list
  (the first form of this PR; it put a bad file in the user's folder on the
  pill though no document used it).
  **Cost to change:** small. One loop in `setup_refusals::collect` and one
  key test; the refusal data stays on `MachineEntry::refusals`.
- **Chosen:** the trunnion page says "Post refused" and the rotary page says
  "Index swing refused". Each reason is a Failed row of the card
  (`issues_card/setup_refusals.rs`), with the fix "Choose machine".
- **Cache:** the setup rows are built once per edit revision in one slot. The
  slot holds only the rows of the current revision. `doc_version` only grows, so
  opening a document replaces them. A test pins `len()` for a fixed refusal and
  for an opened document.
- **Row key:** `IssueRow::key` adds the level word and a hash of the whole
  cause (fixed-key `DefaultHasher`), so two rows with the same fix and subject
  keep their own open state, and one issue keeps its key from frame to frame.
  A prefix of the cause is not unique (two index-swing rows share it).
  Dropped: a text prefix. The key of a row whose cause text changes (a Stale
  row's move count) changes with it; its open state then closes.
- **Machine rows and the disk:** the trunnion and rotary rows read the machine
  that the document holds (`machine::of_setup`), not the file. A changed file
  reaches the rows through a mount command, which moves `doc_version`.
- **Status line (UI owner, #6176 comment 7557130513):** a refused post says
  "Post refused (nothing was written)" and no reason, in `state.rs`,
  `state_browser.rs` and `state_per_op.rs` through
  `post_refusal_note::status_line`. A failed restore says "Post refused (not
  all restored)". The per-operation post now also sets the refusal window, so
  its reason has the window and the Issues card row "Post refused: ...".
  Dropped: the reason on the line.
