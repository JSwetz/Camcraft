## #5855 - Use the active program for freshness checks in verification and posting

**What was decided.** The post, the script's `cam.verify` and the MCP
`verify` tool read one answer to "which operations are in the program":
the new module `crates/app/src/active_program.rs`. It gives the ordered
membership (`membership`: the active operations and the suppressed ones,
both in program order), the two refusals of an empty program, and the
dependency rows (`suppressed_dependencies`: an active operation that was
generated against the cut of a suppressed operation ahead of it).

- `posting::gated_ops` and the review clause take their operation list from
  it. `posting_suppressed` formats the dependency rows; its refusal text is
  unchanged.
- `cam.verify` decides "is the program fresh" over the active operations
  only. A stale, failed or never-generated operation that is suppressed no
  longer skips the gate and no longer makes `ok` false.
- Every operation suppressed: `verify` answers `ok: false` with the gate
  problem `no operations to post: every operation is suppressed`, the same
  words as the post. It is a problem, not a `skipped` gate.
- A suppressed operation named in `cam.verify("Name")` or MCP
  `verify { name }` is answered, not refused with an error: `ok` is
  `false`, the report names it under `not_in_program`, its row carries
  `suppressed: true`, and the gate still judges the active program.
- The report always has `not_in_program` (the suppressed operations in
  scope). Without names it is information only and does not change `ok`.
- In the MCP report, the cached findings of a suppressed operation say
  `blocks_post: false`: that operation does not post.
- `cam.operations()` and the `operations` rows of `verify` still list each
  operation of the document, suppressed ones included.

**Why.** The post dropped suppressed operations before the freshness law;
`verify` read the freshness of the whole inventory first. A stale
operation that the user had suppressed made `verify` skip the gate
(`ok: false`) for a program that the post wrote. The opposite case was
worse: with a stale suppressed predecessor, `verify` skipped the gate and
so did not report that an active rest pass relied on the cut of that
predecessor, while the post refused it by name. One shared membership
makes the three paths agree by construction.

A named suppressed operation gets `ok: false` because `ok` means "the post
would write this". The post does not write a suppressed operation, so a
`true` would be a wrong answer about the operation that the caller asked
for. An error was not chosen because `verify` is a question: its other
negative answers (stale, held by a warning) are reports too, and an agent
that reads `not_in_program` knows what to do.

**Considered and dropped.**

- Filter suppressed operations out of `script::inventory`. Dropped:
  `cam.operations()` reads the same list and must show the whole document.
- Refuse `verify("Name")` of a suppressed operation with an error. Dropped
  for the reason above.
- Leave the suppressed rows out of the `operations` list of `verify`.
  Dropped: the caller would lose the status of an operation that is still
  in the document.
- Refuse `verify` on a document with no operation at all with `no
  operations to post`. Not changed here: the issue is about suppressed
  operations, and that answer keeps its present form.

**Cost to change later.** Small. The membership is one function with three
callers. `not_in_program` and the row key `suppressed` are new keys of the
verify report (`VerifyReport` in `cam.d.ts`); a caller that reads them
would need a change if they are renamed. The skill text
`.claude/skills/camcraft-mcp/SKILL.md` (a process file) does not name the
new keys yet.
