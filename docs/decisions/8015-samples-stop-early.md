## #8015 - A move that is sampled in part is not judged

**What was decided.** `samples` of the stock check says whether it covered the
whole move. It did not when segments remain at the 20,000 point limit, or when
one segment needs more than 20,000 points and its points are thus more than one
cell apart. Such a move is named not judged on its line for each check that
reads its points (stock for a rapid, holder law, spindle), one time for each
line, and that check prints no pass. A failure found on the points stays. The
move is still cut whole.

**Why.** A check that reads a part of a move cannot prove the rest clear.

**Dropped.** A higher limit or no limit: it moves the silent gap or loses the
bound on time and memory. To read the whole move in blocks: more code and run
time for moves of more than 20,000 cells.

**Cost to change.** Local to `crates/simview/src/check/stock.rs`.
