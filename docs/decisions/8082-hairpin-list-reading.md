## #8082 - The diamond list-order law accepts both tie readings

**Decided.**

- The law
  `hairpin_load_the_list_of_the_diamond_is_not_a_cut_order_and_the_front_order_is`
  stays. It does not require one rank pattern.
- The four branches of each diamond front have the same width. The diamond
  is symmetric, so each chosen start is the same distance from S. The rank
  is then the polar angle of the start that the order keeps.
- That tie has two readings. Both are this plan. The hairpin stage does
  not change.
- The front order is 1.801 mm on both readings. The limit is 2.0 mm.
- When each branch keeps its rank, the list order is 1.801 mm.
- When a rank changes, the list order is 3.200 mm. That is the reading in
  `docs/decisions/7937-hairpin-list-order.md`.
- The list still puts a later front before an earlier front. The link
  stage (b4) orders the strokes.

**Readings** (diamond pocket R25, step 1.6, first front 12; the deepest new
material of a cut; the limit is 2.0 mm; 17 strokes):

| Reading | Rank pattern | List order | Front order |
|---|---|---|---|
| This run, main `3d2b48d072eec88e8de167dc219c5b855af05ffc`, 10 runs | each branch keeps its rank | 1.801 mm | 1.801 mm |
| Review of PR #8086 on head `88732f781bf3ff716ad6f0df563aa24298171e22`, and #7937 | a branch changes rank | 3.200 mm | 1.801 mm |

On this run, fronts 1 to 4 each have four branches of one width (16.486 mm,
9.121 mm, 4.876 mm, 1.345 mm). Branch 0 keeps rank 0. The command was
`cargo test -p camcraft-pathkernel --test laws hairpin_load_the_list_of_the_diamond -- --test-threads=1`,
also with `RAYON_NUM_THREADS` 1 and 16. Each run printed the same ranks.

**Why.**

- The law on main requires a rank change and a list order above 2.5 mm.
  This run fails that law at `hairpin_load.rs` with `swaps=false` and a
  list order of 1.801 mm.
- The review of PR #8086 measured the other reading on the same pathkernel
  sources: a rank change, and a list order of 3.200 mm. Main's law passes
  on that reading. A pin of only one reading is red on the other host.
- The law now pins the facts that hold for both readings. The front order
  stays at or under the limit. The list order is above 2.5 mm only when a
  rank changes.

**Dropped.**

- A required rank change on every host. This run has no rank change.
- A required list order of 1.801 mm on every host. The other reading is
  3.200 mm.
- A change of the planner. The tie is in the branch order, and this issue
  does not change that stage.

**Cost to change later.** Low. This law and this file. A third reading, or
a list order that breaks the front-order limit, fails the law.
