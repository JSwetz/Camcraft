## #8035 - the Hurco export states no gauge length for a drawn or imported holder

**Decided:** a Hurco `.TCM` row writes `AbsoluteGaugeLength` only when a
length is stated for it. The export row's `gauge_len: Option<f64>` is now
`gauge: RowGauge` with three cases:

| Holder of the document tool | `RowGauge` | The file |
| --- | --- | --- |
| No holder body | `Stored` | the record's `holder_len`, as before |
| Library holder (picked or the machine default) | `Known(gauge_len)` | the library gauge length, as before |
| Lathe body (a boring bar) | `Stored` | the record's `holder_len`, as before (a lathe body leaves the record as it is) |
| Drawn profile, imported mesh body, component stack | `Unknown` | no element |

For an `Unknown` row the export still writes the file. It returns one
warning for each such tool, by name and number (`warnings` in the MCP
and script result; the app's status line shows the first five and how
many more). The warnings come only with a Hurco file. The holder
diameter refusal is kept as it was: an `Unknown` row whose holder stands
above the shank (`holder_len` over 1e-4 mm) is refused when that holder
is not the cylinder the import infers with a length (twice the shank,
at least 20 mm); a body that ends inside the shank has no holder above
it (0 by 0), which is what the import reads, and is checked as before.
So, for every tool of the document:
- refused on main -> refused here, with the same text;
- written on main with a body's height as the gauge length (a drawn,
  imported or stack holder above the shank) -> written without the
  element, and named in a warning;
- written on main with no element (a drawn body inside the shank) ->
  the same bytes, and named in a warning (it states no gauge length);
- every other tool -> the same bytes.

**Why:** on main the export took `judged.holder_len` for any body that
is not a library holder: the height of the body above the shank top,
which the collision checks read. It wrote that as the gauge length
(probe on main c23045ac84: 38 mm for a drawn 62-100 mm profile, 40 mm
for the 35-75 mm box body of `tool_csys_box_iso13399.step`).

The element can be left out:
- WinMax writes files without it: the user's export from a VMX30U
  (WinMax 09.01.393.30, on #2573, described on #2566) has the element on
  117 of its 119 tools.
- Our reader already takes a missing element as "no holder"
  (`holder_len` and `holder_d` 0), and our writer already left it out for
  a zero length.
- What a WinMax control does when it imports a tool without the element
  is not known. Acceptance of our partial files on a control is not
  known either (#2566, still open).

So the file states nothing that nobody measured, and the warning says
which tools have no length in it. A control may read a tool without the
element as one with no length, or as not calibrated; either way the
operator measures or enters the length at the control, which the
warning and the guide say.

**Considered and dropped:**
- Refuse each drawn, imported or stack holder. That drops tools that
  the file can carry with no false number.
- Write those tools also when their holder is wider than the inferred
  cylinder (the file carries no holder for them in any case). It would
  write tools that are refused today; that is a looser guard, so it is
  left to the maintainer.
- Write the stack's resolved length (tip to gauge line, `Derived::gauge_len`)
  for a component stack. A library holder writes the gauge line to the
  nose face, so one element would again hold two quantities.

**What was checked and not changed:**
- **Library holders and the machine default holder** write
  `HolderRef::gauge_len`, the gauge line to the holder's nose face; the
  Document tool list shows `gauge_len + projection`. Hurco's public help
  ("Tool Calibration Modes") defines the absolute tool length as the
  length from the spindle nose to the tool tip. Whether WinMax reads
  `AbsoluteGaugeLength` as that length is not known. If it does, a
  library holder's number is short by the projection. This does not
  reach a file today: a probe over all 473 library entries at every
  shank they take (0.25 mm steps) found no tool that the export writes.
  Each one is refused by the holder diameter check, because no library
  holder is as narrow as twice its shank. The machine default is judged
  no narrower than the library holder, so it is refused too.
- **A bare tool** writes its record's `holder_len`. That is the number
  a `.TCM` import put there (the same element), or the holder cylinder
  that the user entered, or a catalog's stand-in (35 mm). The file cannot
  tell them apart. It is the same question as the library holder's, and
  it is left as it is.
- **A component stack** with a holder body: the probe found none that
  the export writes. The stack's tool shank is widened to the holder
  body where it sits in the bore, so the inferred holder is never the
  body's width. It is classed `Unknown` so that a stack that does reach
  the file states no length.
- **PathPilot** has no gauge column; its rows write `Z offset` 0 for
  every tool, so it has no such fault. A drawn holder is refused there
  by the cutter geometry check, as on main.
- **MCP and scripts** go through `tool_table::export_for_path`, the same
  function as the app.

**Cost to change later:** small. If the maintainer rules on the library
holder's quantity, `row_gauge` in `crates/app/src/tool_table_gauge.rs`
is the one place that chooses the number.
