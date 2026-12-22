## #8045 - Post-merge reports wait in one queue, and close only what they contain

**Decided.** The report jobs keep one shared concurrency group with
`queue: max`. Up to 100 reports wait and none is cancelled. A green report
closes a "main is red" issue only when its commit is the commit of that issue
or a descendant of it. When the order is not known, the issue stays open. When
GitHub cannot be read, the script stops with an error before it writes.

**Why.** The issue asked for one group for each commit. Then two reports can
run at the same time. GitHub issues have no lock: an old green report and a
new red report both read the old state, and the green one closes the issue of
the red one. The queue removes the cancelled reports and keeps one report at a
time.

**Dropped.**

- One group for each commit, with a second read before each write: the time
  between the read and the write gets smaller, but it stays.
- A log of the results as issue comments, with a repair loop: it adds one
  comment for each green commit of `main`.

**Known limits.** More than 100 waiting reports: GitHub cancels the extra ones.
An open issue without the commit marker does not close itself. The next red
report gives it a marker, or a person closes it. A report job that
fails (it cannot read or write GitHub) must run again: until then its red commit
is in no issue, and the green report of an older commit can close the open
issue. `post-merge-hold.sh` reads the runs, so the merge hold stays.

**Cost to change later.** Three lines of the workflow and one script.
