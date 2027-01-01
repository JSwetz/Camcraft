## #9984 - Parallels and a step block in a jaw of a mod vise hold the post

**Decided:** The law of #9966 reads three kinds of steel now: a block, parallels and a step block. Parallels are read as two bars. A step block is read by its steps. The room between the bars and over a low step is no steel. The text names the steel, the jaw and the depth.

**Why:** The steel cannot stand where it is drawn. The operator puts it against the jaw, nearer to the cut, and each fixture check read it in the wrong place.

**The choices:**

- **The depth is the way out of all the steel out of all the jaw.** #9966 has this for one box of steel. With two bars, the second one can still be in the jaw when the first is out. The figure is the shortest straight move along a face or an edge of the two, after which nothing is in that jaw. A shorter slanted move can exist; the figure is always sufficient.
- **The rule that holds did not change.** An accessory is held when one of its boxes is in one box of the jaw by more than the contact tolerance (`held_stock::TOL`). A block has the same answer and the same figure as before.
- **Steel in two jaws is told the two repairs.** A pair that is wider than the opening has a bar in each jaw. The move out of one jaw goes deeper into the other, and the pair that the program offers is such a pair at most openings. But long steel can also stand in the two fixed jaws of two vises side by side, and there one move clears both. Each jaw keeps its own hold with its figure. The text says that the steel is in two jaws: move it clear of each jaw, or use steel that fits between them.
- **An imported shape is said, not held,** as for a block (#9966). A shape that is imported over parallels or over a step block is not read by the old sizes. Where the box round it meets the jaw, the post gives the warning that nothing checked the pair.

**A figure of the issue that is not used:** the issue asks for "6.000 mm" for a bar of 6 mm that is all in the jaw. That is the thickness of the bar, not the move. With the pair at Y-24 the back of the bar is 10 mm behind the face, so the text says "10.000 mm".

**Dropped:** the box round the pair or round the step block (it holds a pair with a jaw between its bars, and a step block with its low step over the insert); one hold for each bar (two lines for one mistake).

**Not in this change:** a strap clamp, a soft jaw and a rotary subplate in a mod vise jaw.

**Cost to change later:** low. The law is one file, `crates/app/src/seat_check_mod_jaw.rs`.
