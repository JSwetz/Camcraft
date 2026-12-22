## #7284 - Shape choices of the `nest_sheet` MCP tool

**What was decided.** Four shape choices for the stateless `nest_sheet`
tool over `camcraft_geometry::nesting::nest`:

1. `container_part` serializes as an object `{"part_id", "instance_index"}`
   (or `null`), not as the solver's `(String, usize)` tuple.
2. The tool does not expose the solver's `open_chains` input: a part is a
   closed `outer` loop with optional `holes`.
3. A `rotation_step` given without `"rotation": "fixed_step"` is refused
   by name, not ignored.
4. The answer omits the solver's region fields (`waste_region`,
   `used_bounds`, `usable_sheet`) and the per-placement geometry
   (`net_area`, `outer`, `holes`, the footprints).

**Why.** (1) A named object reads clearly in JSON and matches the other
answer rows; a two-element tuple forces the caller to guess the order.
(2) The issue's "Done means" asks for rectangles with quantities,
spacing and rotation; the schema stays small, and the solver keeps its
open-chain support for other callers. (3) The repository's law refuses
typos and never silently ignores an argument: a stray `rotation_step`
would otherwise read as "the rotation is constrained as asked".
(4) The issue lists the answer fields it needs; the caller already holds
every part's geometry from its own input, so the compact answer keeps
the tool's output small in an agent context window.

**What was considered and dropped.** Exposing `open_chains` now (dropped:
not asked for; a filed `MCP:` issue can add it as an additive schema
change); the tuple form for `container_part` (dropped: unreadable keys);
ignoring a stray `rotation_step` (dropped: against the refusal law);
echoing the placement regions and geometry (dropped: redundant with the
input and the sheet size).

**What it would cost to change later.** All four are additive: adding
`open_chains`, region fields or a tuple form behind a flag extends the
schema and the answer without changing an existing field. Changing
choice 3 to an ignore would weaken a refusal that callers may rely on.

**Two further records.**

5. The one-line tool bullet in `.claude/skills/camcraft-mcp/SKILL.md` is
   recorded as the tool's doc line, not as a process change: the issue's
   "Done means" names it ("the MCP skill doc lists the tool"), and the
   repository's own record treats that file's tool list as product docs
   (the bulk-merge record of a merge that touched the same file says
   `Process change: no`). No rule of the file changes.

6. The nested schemas of `sheet` and `parts` items state no
   `additionalProperties`: the dispatcher's nested-key check
   (`nested_keys::unlisted`, #4783) takes a nested schema that does not
   declare the keyword as closed and refuses an unknown key by name, so
   the refusal works with the keyword absent. Declaring
   `"additionalProperties": false` on a nested schema switches that
   refusal off (the check steps aside when the schema states closure
   itself), and the handler would then have to enumerate the known keys
   itself - more code, and against the convention the other tools
   follow. Why: the pinning test found it (an unknown nested key was
   silently accepted). What was dropped: the explicit declaration and a
   handler-side key check. Cost to change: none - the declaration is one
   keyword, and the test pins the refusal either way.