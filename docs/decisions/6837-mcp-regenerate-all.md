## #6837 - MCP: Regenerate all

**Decided.** `generate` takes an optional `all: true`. It regenerates every
operation of the program through `RegenerateProgram`, as one undo step.
`all` together with `name` is refused. `all: false` and no `all` keep the
generate of before. The synchronous tool and the headless background lane
take the same request and answer through one function
(`mcp/tools/generate.rs`, `program_outcome`).

**Why.** The issue keeps both existing forms and asks for an explicit
request. One more argument on the tool that already generates keeps the
tool list and each document that lists tools unchanged.

**Dropped.** A separate tool `regenerate_all`. It would add a row to the
tool table and to each document that lists tools, for the same command.

**Cost to change.** Add the tool row, point it at the same handler, and
regenerate the tool reference.

### Document change during a background run

**Decided.** The MCP session has no document version, unlike the ribbon's
`doc_version`. The background lane takes a snapshot of
`(History::identity(), History::done_entry_ids())` when the call starts.
Each landing needs an equal snapshot and `ProgramBatch::still_current`.
Otherwise the whole batch is discarded and nothing is written.

- An edit, an undo or an opened project during the run changes the
  snapshot.
- An undo followed by a redo of the same entry gives back the same
  entries, and so passes the snapshot. That case relies on the per-round
  `still_current` check: each landed round and the round in flight must
  still read what they read when they were staged.

**Why.** Each document edit goes through the History. The entry ids are
unique across replacement edits, so the snapshot sees each new edit.

**Dropped.** Refusing every call while the run goes on. The background
lane exists so that reads and saves answer during a long generate.

**Cost to change.** Add a document version to the MCP session and compare
that instead.

### Wire parsers moved

**Decided.** `generate_call`, `tool_call_id` and `cancelled_request` move
from `mcp/background.rs` to `mcp/background/wire.rs`, unchanged except for
the new `all` form of `generate_call`.

**Why.** `background.rs` is near the size limit, and the program lane
needs hook lines in it. The program lane itself is in
`mcp/background/program.rs`.

**Dropped.** Growing `background.rs`.

**Cost to change.** None. It is a module boundary only.
