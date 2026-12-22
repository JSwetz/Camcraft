## #6873 - nclint: the Labs nc-lint engine as a core crate with typed commands and a CLI

Source: CamCraftLabs `crates/camcraft-nclint` (Apache-2.0, our own code made for this
fold-in), copied with its `rules/` data and tests. The scope is in the issue body and in the
clarification comment
(https://github.com/NeoTech/Camcraft/issues/6873#issuecomment-7680488944).

**1. One crate `crates/nclint` (package `camcraft-nclint`), with the CLI as a `[[bin]]` target.**
- What: the library and the `nclint` binary are in one package. The binary is
  `src/bin/nclint.rs` and uses only the public command API.
- Why: the xtask plan maps a directory to `camcraft-<dir>`. One package adds no `camcraft-*`
  edge, so no edge decision is necessary (`docs/process/code.md`, "No new dependency between
  our crates"). Other crates use the same shape (`camcraft-cl`, `post`, `camcraft-tools`).
- Dropped: a separate `crates/nclint-cli` crate. It adds a new edge and a second package, and
  it gives no benefit while the CLI has no dependency that the core does not have.
- Cost to change: low. Move `src/bin/nclint.rs` to a new crate and add one edge record.

**2. The command layer: a small `Command` trait with typed requests and results.**
- What: `command::{ListControls, Lint, RenderReport}`. Each command implements
  `Command { type Output; fn name(); fn run() -> Result<Output, CommandError> }`. The results
  are serializable DTOs (`ControlList`, `LintReport`, `ProgramReport`, `FindingReport`).
- Why: `crates/app`'s `Command` is `apply`/`invert` on the ECS world, for undoable document
  changes. A lint reads input and changes no document, so undo does not apply. The shape
  that is the same is "a typed request that runs to a typed result or a named refusal". The
  `name()` gives the stable id for a later MCP tool or script verb.
- Dropped: an enum `Request`/`Response` dispatcher. Nothing calls it yet. It can come with the
  MCP tool.
- MCP: this PR adds no MCP tool. The commands are not document commands yet, and the UI and
  post hook are out of scope in the issue. An `MCP:` follow-up is filed when the app calls
  the commands.

**3. The rendering of a report is a core command (`RenderReport`).**
- Why: the clarification puts no lint logic in the CLI. The brief, text, Markdown and JSON
  forms are made in the core, so the app, MCP and the CLI print the same report.

**4. Bounded reads.**
- What: `read::read_text(path, limit)` reads at most `limit + 1` bytes, then refuses a larger
  file (`TooLarge`) or text that is not UTF-8 (`NotUtf8`, with the byte offset).
  `RuleSet::load` now uses it with `MAX_RULE_FILE_BYTES` = 4 MiB (the largest shipped rule
  file is below 20 KiB). The `Lint` command reads each program with `MAX_PROGRAM_BYTES`
  = 64 MiB.
- Why: Prime Directive. A huge file or a device file must give a clean error, not use all the
  memory. The limits are software limits of this crate, not machine values.
- Dropped: a lossy UTF-8 read. A replaced byte can change a word, and the report would then
  describe text that is not in the file.

**5. A lint request is refused as a whole when one program cannot be read.**
- Why: a report that leaves out a program looks clean for that program. A refusal names the
  file.

**6. CLI behaviour.**
- Exit status: 0 = no error finding, 1 = an error finding, 2 = a usage error or a refused
  command. A warning does not fail the run (the rule's `severity` is the gate, as in Labs).
- `--log <file>` writes the same rendered report that goes to standard output.
- Arguments are parsed by hand, as each other CamCraft binary does. No new dependency.
- Dropped for now: `--rules <file.json>`. The `RuleSource::File` request exists in the core
  for the app and MCP. The CLI of the issue takes `--control` only.

**7. The tests are one directory suite, `crates/nclint/tests/nclint/`.**
- What: the folded-in `rules`, `citation` and `goldens` tests, plus new `commands` and `cli`
  tests, in one test binary (`docs/process/testing.md`, "New tests join a directory suite").
- `goldens`: in CamCraft, `crates/app/tests/golden/nc` always exists. A missing directory is
  now a failure. The Labs form skipped the test unless `CAMCRAFT_REQUIRE_GOLDENS` was set.

**8. The gate registration is part of this PR.**
- `cargo xtask gate quick` selects only the crates in `ALL_CRATES` (`xtask/src/plan.rs`), so
  the PR adds `nclint` to `BATCH_CRATES`, `ALL_CRATES` and `CLIPPY` (a correction of the first
  draft of this text, which said that `xtask/` was not changed; #7596). The gate lists include
  `nclint`; the tests of the crate also run with `cargo test -p camcraft-nclint`.
