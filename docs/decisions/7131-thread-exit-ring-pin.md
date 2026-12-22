## #7131 - a through-hole Thread op at a split exit face: a pinning test only

**What was decided.** The issue is closed with a pinning test and no change
to the verify code. The grant that #7306 brought (`mouth_facets` in
`verify::thread_opening`, the exit plane of a through bore) already clears
the reported findings. `crates/app/tests/operations/thread_bore_exit.rs`
holds the case at the app level: a 3/8-16 thread through a plate 18.542 mm
high, with the exit face split by a circle at the minor radius + 0.4 mm.
Two controls hold the post at the same face: a helix 0.1 mm past the model's
major circle, and a solid under the exit.

**Why.** #7306 has unit tests of the grant on a synthetic plate. No test
showed that a through-hole Thread op passes `verify` and posts, which the
issue asks for. Without the exit plane in `mouth_facets`, the new test fails
with 15 blocking findings, the number that the issue measured.

**Considered and dropped.** One test for each ring radius that the issue
measured (minor + 0.3, + 0.5, 4.7625 mm): the same grant clears them all,
and + 0.4 mm is the case with the reported signature. A copy of the mesh
helpers in the new file: the helpers of `thread_bore_mouth.rs` are shared
with `pub(super)` instead.

**Limit.** The reporter's part is not available. The match is by the
signature of the findings, not by that model.

**Cost to change later.** None: test code only.
