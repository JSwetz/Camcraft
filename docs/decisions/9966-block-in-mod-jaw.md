## #9966 - A block that is drawn in a jaw of a mod vise holds the post

**Decided:** The seat check reads each block of a setup against each mod vise jaw of that setup. Steel in steel over the contact tolerance (`held_stock::TOL`, 0.02 mm) is a hold of the kind `fixture_in_a_jaw`. The text names the block, the jaw and the depth. The word "the part hangs" does not cover it, and no seat step moves the block: only the user knows where it stands on the machine.

**Why:** The block cannot stand where it is drawn. The operator puts it against the jaw, nearer to the cut, and each fixture check read it in the wrong place.

**The choices for a mod vise jaw:**

- **The steel, not the drawn solid.** A jaw is two boxes, the body and the insert, each with its own width and height. The drawn solid takes the wider one for both. A block can stand beside a narrow insert, so the law does not hold it there.
- **The real pose.** The test is the separating axis test for two boxes. A turned or tilted block is read as it stands. The box round it would hold a block that is clear by its corner.
- **No stock is read.** The law comes before the stock in the two paths. Thus a stock in two pieces, or no stock, does not hide the block.
- **The depth is the distance to move.** It is the shortest straight move after which the block is in no part of the jaw. Out of the insert alone a block can come into the body behind it. The way down does not count: the jaw stands on the plate.
- **An imported shape is said, not held.** `main` has no hold there. A user can import a jaw that is cut for the block over the built-in one. The jaw then keeps its old sizes, and they say nothing of the cut. Where the boxes round the two real shapes meet, the post gives a warning that nothing checked the pair.
- **The hold comes after the seat**, also for a stock of the setup itself. The seat button takes the first hold of a fixture. With the hold of the jaw first, it refused a block that has a seat.
- **Each jaw, also of a spare pair.** The law does not ask if the vise has the stock.
- **A file of its own, on `main`.** It does not wait for #9721. The block reader of #9721 is for the plan of a plain vise, with a grip step and a bed. A mod jaw has neither.

**What stays as on `main`** (the decision https://github.com/NeoTech/Camcraft/pull/9983#issuecomment-8254350793). An imported block or pair at an empty or tilted vise is read by its old sizes (#10009). So a right job whose real block is clear of the vise stays refused there, with the same words. The user moves the piece, or makes it by its sizes in CamCraft.

- An earlier head of this change read such a piece by its real shape and let that hold go away. Reviews and one audit found jobs with steel in steel that `main` refuses and that those heads posted, the last ones with a soft jaw that is not square to its vise.
- That part is out of this change. It repairs no wrong program. It is saved on the branch `issue/9966-part-2-imported-block` of the fork `mkinney/Camcraft`, with its tests, and it comes later as a change of its own.
- What is left only adds holds and one warning, each at a mod vise jaw. No hold of `main` goes away.

**Dropped:**

- a hold for an imported shape at a mod vise jaw. `main` has none. The user deletes the jaw and adds the same steel again, and then nothing reads it;
- `block_spans` and `block_across_within` of #9721. That PR is in rework, and its across span is not exact for a tilted block.

**Not in this change:** parallels, step blocks and clamps in a mod vise jaw (#9984).

**Cost to change later:** low. The law is one file, `crates/app/src/seat_check_mod_jaw.rs`, with one call in each of the two paths (own stock, taken-over stock).
