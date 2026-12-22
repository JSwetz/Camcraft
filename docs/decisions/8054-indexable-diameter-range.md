## #8054 - A diameter outside the range of an indexable body is refused

**Decided.**

- A tool with the facts of an indexable cutter body has a diameter in the
  range of that body: from its nominal diameter to its maximum diameter, with
  a slack of 0.000001 mm. The rule is one function,
  `Tool::indexable_diameter_refusal` (`crates/tools/src/milling_cutter_facts.rs`).
- `Tool::why_not_sane` reads it. Thus each command that lands a tool refuses
  such a tool by name: the tool editor, MCP `edit_tool` and `add_tool`, an
  assembly edit and a library import. The refused command changes nothing. A
  `.camtools` file with such a row is refused as a whole, as for each other
  rule of the tool law.
- A saved project that already holds such a tool opens. The tool is held, as an
  invalid dovetail is (#4691): the open says why, the numbers and the facts in
  the document stay as saved, and generate and post refuse the operations of
  that tool by name. The cached toolpath of these operations is dropped. The
  hold ends when the diameter agrees with the body again.

**Why.**

- The indexable gate judges APMX, lead angle and ramp angle from the facts of
  the body. With a typed diameter of 50 mm on the 25 mm shoulder body, the gate
  took a cut 8 mm deep (APMX 9 mm). It refuses the same cut for the 50 mm face
  mill of the catalog (APMX 5 mm). The program cannot know the limits of the
  real 50 mm cutter, so it must not judge with those of a different body.
- A refusal at the command gives the editor and MCP the same answer. It invents
  no limit and drops no limit.

**The choice of the editor is open.** The issue names three ways and says that
the choice is a UI decision. This change has only the refusal that "Done means"
needs. The maintainers can choose a different flow:

| Way | What it costs |
|---|---|
| A. Refuse (this change) | The smallest change. The user must make a new tool: from a body of the correct size, or a plain mill. A measured diameter that is a little below nominal (a worn or reground cutter) is also refused |
| B. Refuse, and offer the body picker | As A, plus a new button in the editor that opens "New indexable mill". It needs bodies of more sizes: the catalog has four bodies, and none has clamped inserts, which the reporter has |
| C. Turn the tool into a plain mill, drop the body facts and say so in one note | The edit is easy. The gate then has no APMX, lead angle or ramp limit for a cutter that has such limits, so it accepts more. The tool also keeps its component stack, and the next edit of the stack derives the 25 mm cutter again. The edit must detach the stack in the same undo step |
| D. Take the edit and only warn | The gate continues to judge with the limits of a different body. The warning is the only protection |

A change from A to B needs no change of the rule. A change to C replaces the
refusal in the editor's command only.

**Not decided here.** The rule takes each diameter from nominal to maximum, as
the issue asks. On a body with a lead angle below 90 degrees the two differ
(the 50 mm, 45 degree face mill of the catalog). A diameter typed at nominal on
such a mill is less than the diameter that the inserts sweep. `main` takes this
edit too. A stricter rule (only the diameter that `diameter_basis` names) is
possible, and is a separate decision.

**Dropped.**

- A refusal of the whole project file: the user could not open the job to
  correct the tool.
- Only a note at the open, with no hold: generate and post would continue to
  use the wrong limits.
- A larger slack for measured diameters: no source gives a value, and a guess
  here is a limit that nobody chose.

**Cost to change later.** Small: one function and its two callers
(`Tool::why_not_sane` and `repair_hold` in `tool_gate.rs`). No file format changed.
