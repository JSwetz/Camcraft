## #5501 - Machine-mode card in place of the mode tab row (revD slice 7c)

**What was decided.**
- Split the ribbon panel into two cards (`panes/mode_card.rs` and `panes/ribbon_strip.rs`): the machine-mode card at the left (`CARD_SIDE = 8` from the window edge, `CARD_GAP = 6` between the cards), and the ribbon card to its right starting directly with the workflow tabs.
- When the ribbon is open, the machine-mode card renders two controls separated by a horizontal hairline:
  - the active mode button (`Icon::Machine` beside the mode caption, AccessKit label `"Machine mode: <caption>"`), opening the mode list dropdown beneath the card;
  - `"Machine ▾"` under it (painted `"Machine"` with a down triangle, AccessKit label `"Setup machine"` so it does not collide with the operation page's `"Machine"` section tab), opening `UiTarget::SetupNode(active_setup, SetupPage::Machine)` via `actions::target`.
- When the ribbon is folded (`state.ribbon_view.folded`), the machine-mode card matches the folded ribbon height (`ribbon_tab_h`) and shows the mode name only (no icon and no `"Machine ▾"`), while keeping the mode-list click.
- Card width is measured from the active mode caption and `"Machine"` (with minimums `96` pt open, `68` pt folded) so `"Milling"` stays compact while longer mode names such as `"Plasma cutting"` fit without elision.
- Mode selection in the dropdown continues to call `machine_modes::set_machine_mode`. Issue `#5489` (mode-switch confirmation and unfit-operation/post flagging) is still open on `upstream/main`; keeping the call in `set_machine_mode` lets `#5489` wire its confirmation once without duplicating or conflicting with `#5489`.

**Why.**
- Extracting `mode_card.rs` from `mode_tabs.rs` keeps both files well under the 400-line limit while matching the revD-1 and revD-3 card geometry in both dark and light themes at `1366 x 768` and `1024 x 640`.
- Using `"Setup machine"` as the AccessKit name for the painted `"Machine"` button avoids ambiguous `Role::Button` / label collisions with `op_tabs::SECTIONS[5]` (`"Machine"`).

**What was considered and dropped.**
- Placing `Icon::Machine` above the mode name inside the card: at heights below `740` pt (`1024 x 640`, `1280 x 720`), the card is `70` pt tall and vertical stacking leaves too little room above `"Machine ▾"`. Placing the icon beside the mode name keeps one consistent layout at every window height.
- Using a single fixed card width across all modes: a width large enough for `"Plasma cutting"` leaves excess blank space around `"Milling"`, especially when folded.
- Re-implementing `#5489`'s confirmation dialog inside `#5501`: `#5489` is an open separate issue.

**Cost to change later.**
- Self-contained in `crates/ui/src/egui_app/panes/mode_card.rs` and `crates/ui/src/egui_app/panes/ribbon_strip.rs`.
