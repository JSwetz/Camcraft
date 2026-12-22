## #7024 - The Document tool list says which holder a tool has

**Decided.** The Document rows of the tool library read the whole tool body,
not only its library reference.

| Tool | Holder | Gauge |
|---|---|---|
| Library holder | `BT40 ER32 x 115` (as before) | the length (as before) |
| Drawn profile | `Drawn` | `Unknown` |
| Imported body | `Body <file>` | `Unknown`, or `-` for a lathe body |
| Component stack | `Assembly` | `-` |
| No holder | `No holder` | `-` |

- The texts are short, because the Holder column has about 60 points at the
  window's first width. "Drawn profile" was cut to "Drawn ..." there; the
  hover says "a drawn holder profile".
- The hover of the Holder cell says what the collision checks read. A tool
  without a holder is still checked, with the holder cylinder of its own
  dimensions, so the hover gives that cylinder. A turning tool without a body
  has only its cutting edge checked against the stock, and the hover says so.
- `Unknown` has a hover with the reason. The gauge length is never read off
  the outline: the top of a drawn profile is not known to be the gauge line.
- The row drawing has the holder block for each kind of holder, not only for a
  library holder.
- Sort: a drawn profile sorts by its text; an unknown gauge and a tool without
  a holder go last, as a row without a value did before.
- Search: the holder's text is found. `No holder` is not search text, because
  each search for "er" or "holder" would then find each tool without one.
- Catalog rows keep their dashes: a catalog tool states no holder.

**Dropped.** The gauge length of a component stack: the stack has one, but the
list would resolve each stack to read it. The hover says that the list does
not read it.

**Cost to change later.** Low. The texts are in one file
(`tool_library_dialog/list_holder.rs`); no command and no file format changes.
