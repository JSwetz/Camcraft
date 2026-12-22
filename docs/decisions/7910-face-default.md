## #7910 - A new milling Face cuts from the stock top down to the part top

The maintainer decided the default on 2026-12-22 (option 1 of
`7910-face-air-note.md`; his line is on the issue). This entry records how.

**Decided.**

1. **Cut Z is Top of model + 0** (`seed_face` in `kinds.rs`). Top Z stays
   empty, so the Face stages from the stock top (#6549). Top of model is the
   highest point of the parts of the setup, without fixtures. It is a
   reference: when the part or the stock changes, the plane follows.
2. **The highest part counts, not the source.** A Face of the lower one of
   two parts also ends at the top of the higher part. The lower plane would
   put the default beside the wall of the higher part. The user can state it.
3. **Stepdown is 0.5 mm** (`FACING_STEPDOWN`, one constant with the lathe
   Facing). It is the smallest facing depth that the code has. The 5 mm of
   the pocket kinds takes a 5 mm layer in one pass with each tool. A
   stepdown that the cutting data of the tool states replaces the 0.5 mm,
   as it does for the pocket kinds (`cutting_rows::seed_into`). Sizes from
   the tool are #8132.
4. **No part in the document: Cut Z is Top of stock + 0**
   (`seed_face_plane`). Top of model has no value there, and the Face would
   refuse. The Face generates as before and has the note `FACE_AIR_NOTE`.
   A document whose only model is a drawing profile (no solid) reads the
   same. The plane is chosen when the operation is made. A part that is
   imported later does not move it.
5. **A part at or over the stock top:** the Face makes one pass at the part
   top. It cuts nothing and has the note. It does not go to the stock top,
   because that plane is inside the part.
6. **A picked face does not change the default.** #6367 shows the picked
   plane beside the Cut row, and a pick as the default is a later slice of
   that issue.
7. **A 3+2 Face** reads both tops along its tool axis (#2389), so it steps
   from the highest stock point to the highest part point on that axis.
8. **An operation changed to Face** gets the same default. Saved Faces keep
   their numbers: a file without a stepdown still cuts one level.
9. **The words of `FACE_AIR_NOTE` changed.** They sent the user to Top of
   model, which can be the plane that the Face has already. The op page
   finds the note by its first words (`FACE_AIR_LEAD`), because a saved
   project keeps the notes of its cached path.

**Why.** The old default removed nothing, and the later operations paid for
it. The seed is a reference, so the UI, MCP `add_operation` and the scripts
get it through the same two functions (#6882).

**Dropped.** One pass to the part top: a thick layer comes off in one bite.
The plane of the source part: see 2. A refusal when no part is loaded: it
stops the work on a plain block. A fallback at resolve time in
`heights.rs`: a saved height would then mean two things.

**Known limits.** A layer that is a whole number of steps plus less than
0.01 mm refuses by name ("Face levels are too close to post as distinct
heights", #6549); a different stepdown or stock top clears it. A 20 mm layer
is 40 passes. The seeded stepover (3 mm) is not changed here (#8127).

**Cost to change later.** Low for the numbers (`FACING_STEPDOWN` and
`seed_face`). Each change moves the tests that use a new Face.
