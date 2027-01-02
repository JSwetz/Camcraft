## #9692 - the 33 setup suites: one script load for each question, one calculation for each job

**What was decided.**

1. The answers of a post script's manifest are kept by the whole text of the
   script (`camcraft-post`, `post/script_answers.rs`): the work spindle, the
   script voice, the machine kinds, wire EDM, the inverted axes, the file
   extension, the End units words and the declared options. Before, each of
   these questions loaded the prelude and the script again, many times in one
   post.
2. In the tests of `setup_align_hole_kinds` that put a jaw into a casting, the
   answer of the post before the step is calculated one time. Before, the
   caller and the helper each calculated the same unchanged job.

No test was removed, ignored or moved, and no assert was changed to a looser
one. The list of test names is the same.

**Why.** The time of the 33 suites is spread over hundreds of tests. Time marks
showed that a large part of each post is the load of the same unchanged script
before the gates. A change of the grid or of the jobs in the tests would make
single tests faster and the asserts less sharp. The kept answers make each test
that posts faster, and each post of a user.

**The limits of the kept answers.**

- The key is the whole text, not a digest. An edited script is a new text.
- Only an answer is kept. A refusal (a syntax error, a limit) is asked again.
- The run of the program itself always loads the script. The listing of a
  folder, which counts the steps of each script, does so too.
- At most 16 texts are kept. The text that was not used for the longest time
  goes first.
- A script whose manifest depends on the clock or on a random number gets its
  first answer for as long as its text is kept. No shipped post does that. The
  app kept such answers for other questions before (`voices_wcs_rotation`,
  `traverses_at_axis_top`).

**Considered and dropped.**

- One record with all manifest answers, read in one load: a refusal of one
  question would then refuse each other question.
- A kept script engine in place of the answers: its state can change, and it
  cannot go from one thread to another.
- A coarser grid or fewer rows in `program_cuts` and `own_block_model_turn`:
  each row is its own state of the stock, and the issue forbids a looser test.

**Cost to change later.** Low. A question goes back to a load of its own when
its call of `answer` is replaced by `Script::load`.
