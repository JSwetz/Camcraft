## #8111 - nclint: the 13 Labs rule sets, and the 828D mill set from Labs

**1. `sinumerik-828d-mill` is the Labs version.**
- The copy in CamCraft is the first Labs version (mkinney/CamCraftLabs@d6dd8fae). It came from
  one manual, the ROMI D line manual.
- Labs then added the facts of the Siemens programming manual (@c6a0d7a0). That commit put codes
  that only the Siemens manual lists (G643 to G646, G700, G710, G93, G96, G97 and others) into
  rule 05, which cites the ROMI manual, p. 19. That citation was wrong.
- mkinney/CamCraftLabs@62703eea (Refs CamCraftLabs#539) corrected it. Rule 05 has only the codes
  of the ROMI manual again. The new rule 07 cites Siemens A5E48764001B, p. 1194, for the modal
  groups 10, 13 and 15.
- Thus rules 01 to 06 are equal in the two copies. The Labs version adds rule 07 with its own
  citation, and a title that no longer names one manual as the only source.
- Dropped: keep the CamCraft version. Its citations are right too, but it does not see a conflict
  such as `G643 G644` or `G96 G97`.
- Result to know: a block with codes that the two manuals list (`G641 G642`) gives two warnings,
  one for each manual.

**2. The clean and the faulty program of each rule come with the sets.**
- `crates/nclint/tests/nclint/rule_programs.json` has one line for each of the 219 rules. The
  programs are ours, from the Labs rule specs. Labs runs them in its generator crate, which is
  not in CamCraft, and CamCraft changed the checking code after the fold-in (#7596).
- Dropped: only the sample program of each control. It fires one rule of each set, so a rule that
  never fires would pass.

**3. A test compares `builtin.rs` with the `rules/` folder.** No test pins the number of sets. A
file that the list does not name would ship unseen.

**4. One JSON file for each control, also above 400 lines.** The limit of **400-line files** is for
source files. The rule files are data, and rule files above 400 lines are already on `main` (the
longest has 587). `anilam-6000i.json` has 998. A split needs a change of the loader, and the issue
permits no code change. The files stay byte-identical to Labs, so the next sync can compare them.

Cost to change: low. The rule files are data; a later Labs sync replaces them.
