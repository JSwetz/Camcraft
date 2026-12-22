## #8193 - one test for each post route of a V2 path

**Decided.** The six route tests live in
`crates/app/tests/view_prefs/planner_compare_post_hold.rs`, a child of
`planner_compare.rs`, and use its roughed round pocket: `Op0` is a v1 2D
Pocket that alone would post, `Op1` is the 2D Contour planned under
DEBUGGING V2 PATHS. Each test reads the one hold line
(`posting_review::experimental_problem`) in the refusal of its route, and
reads that no NC file was written. The CLI test runs the `camcraft-cli`
binary (`process`) and reads the line in its output.

The window's post job (`posting::job::check` on a `Staged` copy) is read in
both states. #7480 decided that a copy does not hold the switch
(`PlannerChoice`, `document_copy::census`): a world that has the switch set
fails closed and posts in place (`refusal::post_mounts`,
`refusal::post_per_op`, read by tests 1 and 2). Tests 1 and 2 accept either
state: a copy refused with the `PlannerChoice` cause, or a copy whose job
refuses with the hold line, so the tests stay true when a copy carries the
switch (`docs/decisions/7480-planner-choice-census.md`, #7054 S3). Test 6
reads the job on an opened project, which has no switch value and is copied
today.

`cam.post` is read on all four branches of `script::api::v_post`: a named
post and the document's post, one program and one file per operation. The
MCP `post` tool and the CLI `process` call the same function, and their
tests read the named-post branch.

The Post dialog's dry-run verdict (`posting::post_hold`) writes no NC and is
outside this issue.

**Why.** The issue asks for one test for each route, with the line that
names the operation and the switch. Reading the job route where the window
really takes it keeps the test true to the shell.

**Dropped.** Calling the in-process `cli::run`: it returns only the exit
code, and the issue asks for the refusal text. A test that requires the copy
to be refused: that pins #7480's present choice, not the hold.

**Cost to change later.** Low: tests only.
