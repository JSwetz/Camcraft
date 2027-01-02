## #10156 - A clamp beside a B table that a post never turns is read where it stands

**What was decided.** A post that writes A alone never turns a B table under an
A head. For such a post the gate now also reads the steel that stands still in the
frame of the part on the whole path of the A axis. It is one rule, with no list of
angles and no list of turns (`swing_pieces::each_way_about_x`):

- Each move whose two ends are in the YZ plane is read: a held pose, a turn on the
  way of the letters, a turn on a way of its own, the first move and the last.
- A turn is cut in pieces of 1 degree at most along the angle of A, the short way,
  as the posts write it.
- At half a turn a post goes to the one side or to the other by the last digit. So
  the two sides are read, and a strike on either one holds the job.
- A 180 and A -180 are one pose. Their letters are B 180 and B -180, and the move
  between them is read as a held pose.
- The line of the operation is not used. This table turns nothing about it.

**What the first form missed.** The first form read a move as the letters state it,
and left out each move that has a way of its own. At half a turn between A 90 and
A -90 one side is the way of the letters and the other side is not. Only the other
side was read. After a pose past A 90 the clamp was then struck with no message
(the audit of #10326: A 120, A 90, A -90, a clamp at A 20). Now no move is left out.

**The way out is part of the program.** After the last move the post sends Z home
with the head still tilted (#9847). The joint solver had the table at B 180
there, so up on the machine was read as down on the part. Beside a table that
stands, the tool is now read straight up, against each fixture.

**Why.** Past A 90 the letters of a pose say B 180 (A 120 is A 60 B 180). The
gate took them to the joint solver, turned the table to B 180, and read the
clamp there. The program leaves B at zero, and the shank went through the clamp
with no message. Only a turn on a way of its own was read right.

**This is the second line.** #9901 is on `main`: the Haas, Tormach PathPilot and
LinuxCNC posts refuse each tilt of a head. So no shipped post writes these
programs, and no program of a shipped post changes. A script that a user saved
before #9901 does not refuse. The tests use such a script.

**The reading by the joints stays beside it.** The gate knows that a script does
not call the solver. It does not know which letters the script writes. A script
of a user can write the B of the letters, and then the table does turn. So this
change only adds findings, and nothing that `main` holds is released.

**A pose off the YZ plane** keeps the reading by the joints only. A post that
writes A alone refuses it by name, so there is no program with a table that stands.

**What was measured.** 3,600 random jobs with a program, 600 on each of six
machines (the B table with no end, or with a travel; it can wrap, or not). Each
path has 2 to 6 poses over the whole turn of A: the poles, the pose underneath,
half turns, poses 0.01 degrees beside them, and any other one. A feed or a rapid,
the tip held or on a line. The clamp is on the tool at a pose or on the way, on
the one side or on the other, or at any place within reach. The judge reads the A
words in the text of the program, steps the angle by 0.5 degrees or less, and
shares no code with the laws. It has its own geometry. The same seeds ran on `main`.

| By the A words | `main` | This change |
|---|---|---|
| struck, and no message | 104 | 0 |
| struck, and held | 1,123 | 1,227 |
| clear by 0.5 mm or more, and posted | 1,595 | 1,576 |
| clear by 0.5 mm or more, and held | 714 | 733 |
| nearer than that: not judged | 64 | 64 |

No job that `main` holds is released.

**Which right jobs are held now.** 19 of the 1,595, 15 on a feed and 4 on a
rapid, all with a script that is not shipped. On 4 of them the clamp is at a half
turn: the program went to the other side. On the other 15 the shared laws read more
room at a leaning tool than the tool has: on a feed they put an upright column round
it. They do the same at A 60 on `main`.

**Which right jobs were held before.** 714, and they stay held: most of them by the
reading by the joints, which has the clamp at B 180.

**Considered and dropped.**

- To replace the reading by the joints. It would release most of the 714 jobs. But a
  script that writes the B of the letters would lose its only right reading.
- To leave out the one side of a half turn that the post does not take. It depends
  on the last digit of the letters, and a script of a user can choose the other way.
- To read the letters of each move. From A 60 to A 120 they turn B by 180
  degrees. That holds a clamp that no tool comes near.
- A narrower column in the shared laws. It is a change for each machine.

**Limits that stay.**

- The way out is read against the fixtures only. Against the part and the stock it
  is still read with the table at B 180 (#10310).
- The random jobs do not have the way out. Two pins have it.
- The clearance report says "not computed" for a path past A 90, as before.

**Cost to change later.** Low: `swing_pieces::each_way_about_x` and one
reading in `fixture_pole_b::swept_hits`, and `operation::tilted_retract::standing` (app crate).
