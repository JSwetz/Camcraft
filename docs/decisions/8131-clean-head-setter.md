## #8131 - A collaborator's agent can set `clean-head` after a contributor's review

**Decided.** The maintainer ordered the rule on 2026-12-22 (his words are in
the issue). The text is in one place: `docs/process/pull-requests.md`,
"Labels". The skills and the agent files cite it by its bold name.

**Choices in the text.**

- The marker of the review must name the exact current head. A later head in
  class SAME or MECHANICAL does not qualify for a first label under this
  rule. The order says "on the exact head", so the stricter reading applies.
- The rule repeats two limits that were in force: the PR is `MERGEABLE`, and
  no change request is open on the head. Without them, the new setter could
  set a green label that the label table does not permit.
- The agent reads the evidence rows and does not run them again. The
  **Review audit** does that work and does not change.

**Dropped.** A copy of the conditions in each skill: a copy goes out of date.

**Cost to change later.** One rule and its citations. No code reads it.
