## #9692 - the suite `drill_prior`: one proof of one part for each body

**Decided.** The proof that two places of a pattern are on one part (`Solid::of`)
is kept for the carried body and the uncut stock that it was read from
(`rest::carried_cache::solid`). Generate, the status and the post of each
operation ask for it again and again with the same input: 171 times in one test,
54 of its 63 s. The key is the body itself (a `Weak` to the shared body) and the
facets of the uncut stock, compared one by one. At most four are kept on a thread,
and a new or an opened document clears them. This is the pattern of
`side_reach` (#9392) in the same file.

In the tests, a row that reads only the finding of Generate does not post any
more (`finding` in `traverse_over_others_9377.rs`). Before, it ran the whole post and
did not read the answer. No assert, row or test is changed or gone.

**Why.** The order for this step names the tests only. The measurement showed
that the time was in the product: a smaller fixture would hide a wait that a user
has in Generate and in the post too. The stored answer is the same object that a new
read gives, so no verdict moves.

**Dropped.**

- A key from a hash of the input, as `carried_cache::key` has: an equal hash of two
  bodies would be a wrong proof. The identity of the body cannot be wrong.
- `camcraft-app` at opt-level 1: no gain in these tests, and its rebuild goes from 17 s
  to 83 s.
- `camcraft-sim`, `camcraft-post`, `camcraft-geometry` and the dependencies at opt-level 3:
  six slow tests were 13 to 59 % faster in one reading, but each cold build gets longer for each
  agent. That is a choice for the whole fleet, not for one suite. It is a finding on
  the issue.
- A smaller `Solid::of`: its layers have a fixed number of places, so a different order
  of the same steps can give a different answer.

**To change later.** Remove `solid` and call `Solid::of` in `OnePart::laid`. Nothing is
stored in a document.
