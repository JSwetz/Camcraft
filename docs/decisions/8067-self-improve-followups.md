# 8067 - the audit blocker sentence and the self-improve metric wording

## #8067 - Wording fixes of the review follow-ups of #7965

**Decided.**
- `.claude/agents/auditor.md` step 6 gains one sentence: "If the audit
  found a blocker, post a change request and set the labels as **An open
  change request wins** says." It is the reviewer's own sentence of the
  review thread of PR #7965 (discussion_r5003797043).
- In `.claude/skills/self-improve/SKILL.md`, the Worker row changes
  "stale claims (no push or comment for 1 hour)" to "claims with no push
  or comment for 1 hour".

**Why.** Step 6 did not say what the auditor does when the audit finds a
blocker. An auditor that reads only the label sentence of that step can
leave `clean-head` on a PR with a known blocker. The cited rule exists
(`docs/process/pull-requests.md`, **An open change request wins**). The
phrase "stale claims" is a term of the rules (**Claim before any code**:
4 hours; **A claim must be live**: 48 hours). The self-improve metric
measures claims with no push or comment for 1 hour - an early-warning
number, not the rule staleness - so the row names the measurement instead
of the rule term.

**Considered and dropped.** The reviewer's first option for the second
fix: keep "stale claims" and add the two rule citations. It would change
what the metric measures (4 h / 48 h) and drop the 1-hour early-warning
number.

**Cost to change later.** Both fixes are one markdown line each. A revert
is one line in a process-change PR.