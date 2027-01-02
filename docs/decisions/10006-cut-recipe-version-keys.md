## #10006 - one library version for the seven keys, in the table of the project steps

- **One version, 5, for all seven keys** (`deep_peck`, `picks.tabs`, `edge`,
  `predrilled_only`, `retract_feed`, `finish`, `finish_feed`). A release that
  knows version 5 knows all seven, so one step refuses each of them in each
  older release. Dropped: one version for each key, as the project file has.
  It adds six numbers and no older release behaves better.
- **`floor_stock` stays at version 2**, which the releases that know it read.
- **One table.** Each row of `PARAMS_STEPS` has its project version and its
  library version, so a row without a library version does not compile.
  Dropped: a second list of keys beside the table, joined by name.
- **Limit.** A version step written as its own line in `written_version`,
  outside the table, is not seen by the recipe library. No test finds that:
  the comment on the table says where such a step goes.
- **A key that a later release adds** takes the next free library version in
  its row. Version 5 must not get a new meaning.
