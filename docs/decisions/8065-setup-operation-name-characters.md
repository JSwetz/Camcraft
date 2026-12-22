## #8065 - a setup or operation name with a control character is refused at each door

**Decided.** The rule of #8000 (`camcraft_tools::tool_name`) takes what the
name names (`Named::Tool`, `Setup`, `Operation`), so one function holds it.
`CreateSetup`, `CreateOperation`, `PasteOperation` and the project load of a
setup or an operation call it. The load refuses the file and says where to
remove the character, as for a tool.

**Which characters.** Control characters (Unicode Cc) and the two
separators U+2028 and U+2029, which are the whole of the categories Zl and
Zp and end a line in JavaScript and in many viewers. Not more: spaces (also
no-break and ideographic), non-ASCII letters, combining marks and format
characters (a zero-width joiner holds an emoji together) end no line and
stay accepted. The words of the refusal stay "has a control character"; the
name in them shows the character escaped. The rule is one for tool (#8000),
setup and operation names.

**The operation label.** `RenameOperation` and the load of a label keep
their own words and their own limits (1-120 characters: a label is not the
key) and take the characters from the same function, because the label is
what an operation posts as its name. Pattern folder, model group and layer
labels are not changed.

**Generated operation names.** A new operation name comes from the caller, or
from a fixed kind label and a number (`Face1`, `Face to size`). Two are made
from another operation name: the spot drill of a hole pattern (`<name> spot`)
and a paste (`<label> Copy`). No model, sketch, DXF layer, recipe, pattern or
hole group text enters an operation name, so the refusal stops no flow that
had clean input.

**Why.** A name is the text of one `PARAM` record. A line break in it adds
records.

**Dropped.**

- A silent repair at load, for the reason #8000 states.
- A second rule in `app` for setups and operations: two rules can drift.

**Cost to change later.** One function. A project that holds such a name (of
a tool, a setup or an operation, or an operation label) does not open until
the name is corrected in its file.
