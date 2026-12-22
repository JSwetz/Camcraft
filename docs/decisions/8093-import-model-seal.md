## #8093 - Seal the ImportModel fields: private fields and one construction path

**Decided.** All 13 fields of `ImportModel`
(`crates/app/src/commands/import_model.rs`) are private. Stage 1b of #6897.
Reads go through getters in a child module, `import_model/getters.rs`, the
pattern of `update_model/stock_restore.rs`. Writes go through `with_*`
builders on the type. The four preflight helpers (`converted`,
`no_converter`, `checked_budget`, `checked_units`) move to the child module
`import_model/preflight.rs`, so `import_model.rs` stays under the 400-line
rule (331 lines). The getters for the `Arc` fields (`source_faces`,
`brep_faces`, `threads`) return the `Arc` by value, because the move sites
dominate. The other getters return references or copies. No behaviour
change: the same commands build and the same geometry lands. The existing
import tests pass unchanged.

**Dropped.** `pub(crate)` fields: the issue asks for private fields and one
construction path. Getters inline in `import_model.rs`: the file would pass
the 400-line rule. A newtype per field: a bigger stage, not stage 1b.

**Cost to change later.** Low: getters and builders are additive. A new
field needs one getter and one builder, and the import tests pin the
behaviour.