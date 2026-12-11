## #6443 - Command search finds fields of the open operation

**What was decided.** The ribbon's command search (the only palette in the code, #5499) lists Stepdown (Face, Pocket) and Break-through (Drill, Bore, Thread) for the open operation only. A pick opens the Heights section and asks the property page to focus the row. It writes no value and queues no command. On Break-through set to Default, the toggle takes the focus, because the number field is not drawn.

**Why.** The issue names Break-through for Face and Pocket, but those pages have no such field; the code puts it on the hole kinds. Only rows that a page draws on the named section are listed. The set is a static table keyed by kind, so there is no index to rebuild, to keep or to leak: switching the operation switches the rows. The focus request is one slot of egui temp data and is dropped after three frames, so a closed page never takes it later.

**Dropped.** A per-kind index rebuilt on change (more state, same result). Listing Stepdown for every kind that has it (not checked on each page here; more rows can join the table). A new `Cmd` variant (touches the command table and every match on it).

**Cost to change.** Add a row to the `FIELDS` table in `panes/op_field_search.rs`; a test reads it against the live page.

**Apply after a pick.** A numeric field with the focus lights Apply (`numeric::editing`: the buffer may hold an edit that is not in the draft yet). A pick focuses the field, so Apply lights, and it goes dark when the focus leaves. The draft stays equal to the stored operation; a test pins both.
