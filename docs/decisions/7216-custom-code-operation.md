## #7216 - Custom code operation

**What was decided**
1. Added `OpType::CustomCode` (ordinal 52, `OpParams::CustomCode(CustomCodeOp)`) under a new `Section::Utility` admitted on every machine kind (`KindInfo::admits` returns `true` for all `machine::Kind`), with `tool_kinds: &[]` (`mounts_tool() == false`).
2. Stored three fields on `CustomCodeOp`: `code: String` (multi-line NC text), `comment: String` (optional operator comment), and `accept_risk: bool` (default `false`).
3. Placed a single pure-Rust RS-274 word validator and `Record::CustomCode` stream record in `crates/post/src/post/custom_code.rs`, shared by `crates/post` (engine) and `crates/app` (generation, verification gate, posting, UI).
   - Strips `( ... )` comments (refusing unclosed `(` unconditionally) and `; ...` end-of-line comments outside parens.
   - Refuses non-printable ASCII / control characters unconditionally (even when `accept_risk` is `true`).
   - Refuses tracked-state words (`G0`-`G3`, `X`/`Y`/`Z`/`A`/`B`/`C`, `G17`-`G19`, `G20`/`G21`, `G28`/`G30`/`G53`, `G43`/`G49`, `G54`-`G59` and sub-codes, `G90`/`G91`, `T`, `M6`, `M61`, `S`, `M3`-`M5`, `M13`/`M14`, `M72`/`M73`, and dynamic `G#`/`G[`/`M#`/`M[`) unless `accept_risk == true`.
4. Added a default `onCustomCode(line)` hook in `crates/post/src/post/js_host.rs` that formats lines through the post script's `block([line])` (preserving sequence numbers when enabled, or writing verbatim when off, without duplicating an existing `N`-word) and never modifies tracked post state (tool, WCS, units, spindle, coolant, or section preamble).
5. Verification and stock simulation always report Custom Code operations as **not checked** (`status: "not_checked"` in `op_view`, `GateWarning { kind: "not_checked" }`, `GateReport.not_judged`, `Posted.not_judged`, and `setup_sheet::simulate_verdict`). When `accept_risk == true` and tracked-state words are present, `Posted.warnings` explicitly names the operation and accepted risk (`PostWarningKind::CustomCodeRiskAccepted`).

**Why**
- Implementing Custom Code as a first-class `OpType` (rather than a `ProgramEntry`) gives it full operation-list ordering (before the first op, between ops, or at the end), undo/redo, project save/load, setup-sheet visibility, and MCP `add_operation`/`edit_operation` support with zero special-case parallel APIs.
- `Record::CustomCode` bypasses `TOOL`/`PARAM`/`SECTION`/`ENDSECTION` completely so surrounding operations remain byte-identical and post state cannot drift.
- Sharing one Rust validator across generation, verification gate, and post engine ensures defense-in-depth (even raw `.cnc` streams or hand-edited project files cannot bypass the tracked-state guard).

**What was considered and dropped**
- Extending `ProgramEntry` (Pause/Home): dropped because entries fold into the preceding operation's `AfterOperation`, cannot precede the first operation, and do not appear in the setup sheet or `add_operation`.
- Refusing tracked-state words inside `CreateOperation`/`EditOperationParams` (`is_sane`): dropped in favor of refusing at generation, verification, and posting so users can author lines, see the refusal diagnostic, and toggle `accept_risk` without losing their text.

**Cost to change later**
- Low: `CustomCodeOp` and `CustomCodeDto` are additive; `onCustomCode` is a standard overridable `.cps` hook; `Section::Utility` is a single enum variant in `operation/kinds/section.rs`.
