## #7121 - Law (c): no sampling after the last disc has its finding

**Decided.** When no disc is left and no move turns, law (c) still cuts the
section of each later plane, but it does not sample it. A scan of an empty
disc index returns at once.

**Why.** No later sample can change a finding. On the synthetic letter with
93,081 planes, the stock test on 506 million samples and their dedup were
about half of the time of the law. The findings are the same, bit for bit.

**Dropped.** Stop the sections too. It saves most of the remaining time, but a
later plane that cannot be sectioned would then not refuse the job. A refusal
by name above a plane budget: the coordinator wants it only as the last way.

**Cost to change later.** Small: one return value of the plane callback.
