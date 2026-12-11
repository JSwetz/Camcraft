## #5878 - A 3D Pocket in an unmarked model-stock blank stays a gouge refusal; the raw-stock-only tick is the way out

**Decided (unattended; safety floor: gouge check).** No verdict changes. The
thousands of `Gouge` warnings of the issue are the #1094 law at work, not a
fault of the verifier: the fixture imports the blank as a second model and
makes the stock from it, but never ticks "The source model is raw stock only
(not judged as the part)" (`SetStockSourceOnly`). Unticked, the blank is a
model like any other and is judged as a part, so every cut inside it - the
levels at Z 23 and Z 20.3 above the real part's top - is a cut into a judged
model. With the box ticked the same job gives no gouge and posts.

This PR adds only pins (`crates/app/tests/keep_law/model_stock_blank.rs`) on
the issue's fixture (40 x 40 part to Z 20, 40 x 40 blank to Z 26, adaptive
3D Pocket Z 26 -> Z 20, stepdown 3, 0.3 left):

| Case | Reading on main `0556fc279` |
|---|---|
| Blank unmarked (the issue's fixture) | 5344 `Gouge` warnings of 5346, first at move 5; the post is refused |
| Blank marked raw stock only | 0 warnings, no gate line, the program posts |
| Blank marked, a bore 5 mm into the solid part | `Gouge`, the post is refused as a gouge |

**Why.** Which model is the finished part is the user's word (#1094): any
rule that guesses it can be met by a job it did not foresee, and a wrong
guess posts a gouge. "The stock's source stands above the other model, so it
must be the blank" is such a guess. The refusal is already visible and says
what to do: the program gate's line names the model and the checkbox ("the
cut is judged against 'blank', the model the stock is made from ... Only if
'blank' is the raw casting or blank, not the finished part ... tick ..."),
and the unmarked pin holds that text in place for this fixture.

**Considered and dropped.**

- *Leave the stock's source out of the keep law's neighbour parts whenever
  another model is the op's source.* This is the inference #1094 removed
  after its review found two reproductions that posted a real gouge. It
  loosens a gouge check and would need the maintainer's word.
- *Leave out only the cuts above the op source's top.* The same guess with a
  height in it; a stock made from the finished part with a second model
  beside it is the counter-example already pinned in
  `stock_source_verdict.rs`.
- *Tick the box by default for a second imported model.* Off is the default
  of every older document; a default that takes a model out of the verdict
  is a silent change of a safety answer.
- *Put the raw-stock hint on each operation's own `Gouge` warning.* The
  per-move warning carries only a move index today; the hint is on the
  program gate's line, which is what blocks the post. Left for its own issue
  if the operation list should say it too - it changes no verdict.

**Cost to change later.** None taken on here: no code changed. If the
maintainer wants the blank recognised without the tick, that is a change to
the #1094 law and to `stock_source::stock_only_model`; the three pins then
say exactly which reading moved.
