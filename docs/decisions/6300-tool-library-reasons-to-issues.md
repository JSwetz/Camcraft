## #6300 - Tool library window: reasons go to the Issues card (slice C)

**Decided.** The tool library window shows a state word where a page printed
a reason. A row of the Issues card exists only for something that affects the
document (the #6312 rule): the Tool-scope refusal of a command that the user
ran ("Refused - see Issues"; row Failed, cause "Tool library: ...", fix
"Open tool library"), read at row time from the state (`error_for`). What a
page finds in a draft or a picked entry (assembly check, stack values,
holder form check, convert preview) is no issue of the document: the page
shows a word ("Refused", "Warning", "Stack does not resolve", "No preview",
"different", "no match") and the reasons are its hover text. The pages post
them while they draw into `ToolLibraryView::reasons` (cap 64). The long
"Apply or Cancel before you open another holder" hint is gone; the word
"Unapplied changes" stays, and Apply or Cancel is the way on.

**Why.** Owner rule on #6176: surfaces show only a state word, every reason
goes to the Issues card. Posting from the draw keeps one source for the text
(the page's own check) and costs no second computation. The list is cleared
at the start of each frame (the window header) and lives in the view, so it
cannot grow and it goes with the window. A len test pins both.

**Dropped.**
- A document row for each draft reason: a browsed entry would raise a Failed
  row on the Issues card (pre-review of #6334).
- A stored copy in `State`: a second owner of the same text, and it would
  outlive the window.
- Deriving the rows in the card from the state alone: the card would repeat
  the page's gating (which tab, which tool kind) and call cached views that
  need a mutable state.

**Not done in this slice (listed on #6300).** Files that open PRs change:
My library page and its delete prompt (components.rs, #6297), the outline
editor refusal (outline.rs, #6284 and #6298), the recipes "Suggest" status
(recipes_actions.rs, #6153). The disabled-hover reasons of the recipes
(recipes_speeds.rs) and the Left-hand tap hint (tool_settings_grid.rs, shared
with the Properties tool page) stay: the first is a tooltip on a disabled
control (the audit asks the owner), the second needs a row that exists
outside the window.

**Cost to change later.** One module (`issues_card/tool_library_reasons.rs`)
and the `post_tool_reason` calls of five pages.
