## #6897 - Stage 1a seals three command structs; ImportModel goes to stage 1b

**Decided.**

- This PR seals `RepairModel` (name, weld_tol, max_hole_edges),
  `UpdateModel` (name, mesh, threads) and `FaceToSizeSpec` (all ten
  fields) behind private fields. Construction goes only through the
  constructors and the builders of the structs.
- `RepairModel` had 0 external reads and 0 writes: sealing it drops
  three `pub` keywords and fixes no call site. `UpdateModel` `name`
  had one in-crate read (a child module, which still sees the private
  field), `mesh` had 0 external reads, and `threads` was `pub(crate)`
  with one write in `modeled_threads.rs`: the `with_threads` impl
  moved into the defining module, so `threads` is now fully private.
- `FaceToSizeSpec::new(...)` is the one construction entry. Getters
  and infallible setters serve the Stock page draft grid and the
  refusal pins. Validation stays at command creation:
  `FaceToSize::new(world, &spec)` refuses every malformed statement
  by name, before any world change (Prime Directive).
- `ImportModel` (about 149 reads and 27 writes across 55+ files, the
  heaviest in the ui import state and the test fixtures) goes to
  stage 1b, filed as #8093.

**Why.**

- The three sealed structs carry the whole external surface of stage
  1 except `ImportModel`: 0, about 3, and about 26 sites. That diff
  is reviewable in one round. `ImportModel` alone is about 176 sites
  across 55+ files; in the same PR it would bury the small seals and
  collide with in-flight ui work on the same files.
- A validating spec constructor was considered and dropped: the Stock
  page draft is incompleate until the user applies it (tool selection
  empty, numbers mid-edit), and the refusal pins hand malformed
  specs to `FaceToSize::new` on purpose. Command-creation validation
  already refuses every malformed input by name before any world
  change, so a fallible spec constructor would add a second refusal
  site with no safety gain. The spec constructor's doc names this
  law.

**Cost to change later.**

- Getters and setters are additive: a later PR can add accessors, or
  make the spec constructor fallible, without breaking a caller. The
  compiler finds every site.