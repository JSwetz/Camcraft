## #6895 - UI tests build documents through `camcraft_app::testkit`

**Decided.** `camcraft-app` has a module `testkit`, compiled only for its own
tests or with the feature `testkit`. `crates/ui/Cargo.toml` turns the feature
on in one new `[dev-dependencies]` line:
`camcraft-app = { workspace = true, features = ["testkit"] }`. The UI crate
depends on `camcraft-app` already, thus this is no new edge between crates.
It is a feature of an edge that exists.

**Items that the UI tests use** (six functions):

| Item | Wraps |
|---|---|
| `testkit::model` | `model::spawn` |
| `testkit::model_with` | `model::spawn`, then `model::set_facets` |
| `testkit::land_facets` | `model::set_facets` |
| `testkit::pin_rev` | `model::set_rev` |
| `testkit::machine` | `machine::set` |
| `testkit::units` | `units::set` |

**Why.** #6897 makes the world-writing helpers of `app` `pub(crate)`. A UI
test that calls one of these five helpers directly does not compile after
that. `testkit` is in `app`, so it still reaches them.

**Why the caller cannot pass the value in.** The tests write a Flecs world
that `app` owns. A parameter or a recorded file does not replace that write.
Each test would need its own copy of the helper.

**What rebuilds.** A change of `testkit.rs` rebuilds `camcraft-app` with the
feature, and the UI test binaries. The feature is on only for targets that
use the dev-dependencies, so a build of the UI program does not compile
`testkit`.
A UI test build and a UI program build use `camcraft-app` with different
features, so each has its own compiled copy of that crate.

**Considered and dropped.**

- Leave the helpers `pub` for the tests: then #6897 cannot seal them.
- Build each test document with commands only: a test of a cache or of a
  refused machine needs a state that no command gives (a pinned revision, a
  mount whose file is gone).
- A separate crate for the test helpers: it cannot reach `pub(crate)` items.

**Not in this PR.** UI tests also call other writers of `app` directly, for
example `model::set_transform`, `ribbon::pinned_set`, `tool_body::set_body`
and `cutting::material_set`. The take-over order of PR #7231 names the five
helpers above. #6897 needs a `testkit` function for each other writer that
it seals.

**Cost to change later.** Low. The functions are wrappers of one or two
lines, and only tests call them.
