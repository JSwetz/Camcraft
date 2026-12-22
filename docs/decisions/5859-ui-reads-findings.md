## #5859 - The window reads the findings of a refused post (item I3)

**Decided.** The notice and the toast of a refused post are made from the
findings that the post carries. The code that read the reason back (it cut
the joined text at `"; "` and looked each piece up among the cached
warnings) is gone. Which posts are refused, and the reason text, do not
change.

- **A refusal carries its findings.** `posting::Refusal` has the `reason`,
  the engine's `findings` (`post::PostWarning`, item I1) and the `hint`
  that the reason ends with (#4422). The inner post functions, the post job
  (`job::Checked::Refused`) and the three posts of the window
  (`posting::refusal::{post_mounts, post_per_op, post_setup_unwritten}`)
  return it. The public functions of `posting` still return `Err(String)`,
  with the same text: many callers and tests read it. `Refusal` never
  decides anything: a refusal is an `Err`, with or without findings.
- **The finding itself rides the data.** `post::WarnInfo` has a new field
  `finding`: the verifier's `Warning` in its project-file form (JSON). The
  operation, kind and move of item I1 are not enough for the words the
  window shows: two holder hits of one move can have different shortfalls,
  and a shank hit says if it met the part or the stock. `camcraft-post` does
  not know `Warning`, and a new dependency for one field is not wanted.
  `operation::finding_of` reads it back. `PostWarning::to_json` does not
  write it, so no client answer changes.
- **The flute cause is read from the operation.** "The flute is too short"
  is an advisory reading. It holds no post, so it is not among the findings.
  The window reads it from the operation that a finding names by its key.
- **A warning without data keeps its text** in its place in the list. If no
  finding names a move, the whole reason is shown, as before.
- **A reason that already gives its warnings in groups stays as it is**
  (more than `LIST_MAX`, 8 KiB, #6126). The data could now group these too,
  in the window's own words and with the flute cause. That changes the shown
  words and can make a very long list, so it is left to the maintainers.

**What reads differently.** Only refusals that the old reader gave up on or
did not recognize: a script's warning with `"; "` in it beside a finding, a
text that could be cut in two ways, and a first-traverse refusal kept from
the last generation. They now get the groups (and the flute cause); the
whole reason is under "Gate report".

**Dropped.** Finding the `Warning` again by operation, kind and move (one
move can have two findings of one kind); a list of findings kept in the
world or the session (a second state that can be out of date); `Refusal` as
the error of each public post function (hundreds of callers, no gain here).

**Not in this PR.** MCP and CLI (I4). A refusal by the gate, or for a
swallowed record (#7820), has no findings: its reason is shown whole.

**Cost to change later.** Low. The data is in memory only.
