## #2587 - simview window, slice (c): the program and the findings

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below. Slice (c) comes in
parts: the program and the findings first, then the 3D playback (below).

- **Placement.** A second binary, `camcraft-sim-window`, behind the
  feature `window` of `camcraft-simview`, as the slice (a) decision says.
  The default build, its dependencies, `camcraft-sim` and the release
  packages do not change. The window binary is not shipped.
- **Command line.** The arguments of `camcraft-sim check`, parsed by the
  same code. No file dialog and no reload.
- **Model and view.** `viewer` (always built, no UI) holds the lines, the
  findings, the line marks and the selection, so the normal gate tests
  them. `window` (feature) draws it. The view tests run only with
  `--features window`.
- **One read of the program.** `check::judge` reads the NC file itself.
  The window reads the text before and after the check and shows an error
  when they differ. Dropped: a `judge` that takes the text, which changes
  `check` for the window alone.
- **Lines.** A line is marked with the worst kind of the findings that
  name it (FAIL, then NOT JUDGED). A click selects the first finding of
  that kind, so the message agrees with the mark. A finding with no line,
  or a line past the end, marks and selects no line. Failures past the
  report's cap mark no line, and the window says so.
- **Exit code.** When the window closes, the program exits with the code
  of the check, with 3 when the check had not ended, and with 1 on bad
  input. A script cannot read a pass from a check that did not finish.
- **Cut text.** A row shows at most 500 characters of an NC line and 200
  of a message, the selected message 4000, each marked as cut. A frame
  then costs the same for each file size. A judge error is shown in full.
- **Colours.** Those of the active egui visuals, so the window follows the
  system's light or dark theme, except FAIL, NOT JUDGED and weak text
  (notes, line numbers, the hint). egui's stock colours read under 4.5:1
  (WCAG 2.x) on its panels: light 3.76, 2.79 and 2.89, dark 4.31 (FAIL) and
  2.70 (weak). The window has its own for each theme, and a test measures
  what it paints. Text on a selected row takes egui's ink for a selection,
  as a kind colour does not read there. No new edge between our crates: the
  `camcraft-ui-kit` theme was considered and dropped. It gives two items,
  under the five of "No new dependency between our crates", and the edge
  would change the crate reach pinned in `xtask/`, a process file. The
  maintainer can ask for it.
- **Verdict.** The check's own result line. "Named above" reads "named in
  the list" in the window; `camcraft-sim check` prints what it printed.

Provenance: our own window over our own report; egui's documented panels
and virtual scroll area.

## The 3D playback

- **No new dependency.** The sim crate cuts (`PlayWorker`) and draws
  (`Stock::preview`, a ray march on the CPU); egui shows the image. Each
  runs on its own thread, the newest request wins, and the UI thread never
  cuts or traces. No GPU path.
- **The picture uses its own cells.** A stock box takes at most a million
  cells in the picture; the check keeps its cell. Measured on a 200 x 160 x
  20 mm box with 6464 moves, at the check's 0.2 mm: 60 s to build the
  stock and 16 to 72 s for one 640 x 480 picture, uncut or cut. The pane
  states the cell and says when it is coarser than the tool. A feature
  smaller than a cell can be missing from the picture.
- **Traced in bands.** The march uses one thread, so the frame is cut into
  bands of rows, each with an off-axis camera, on all cores but one. A test
  holds the banded picture to the picture of one march.
- **Measured** (release, 16 cores), 640 x 480 / 320 x 240: the box of 80 x
  40 x 10 mm, 0.14 / 0.05 s; the large box, 0.28 / 0.15 s at 0.86 mm. The
  large program takes 1.4 s to build and 4.4 s to cut to its end; the pane
  says when its picture lags the playhead. Fewer cores are slower: one
  thread needs about 1.3 to 2.3 s for 640 x 480.
- **Size.** At most 640 x 480 pixels, half each side while the eye or the
  playhead moves.
- **The playhead runs along the path**, 50 mm a second times 1, 4, 16 or
  64. It is not machine time, as the rapid speeds are not known. The window
  says so and shows no time.
- **Findings.** A click on a finding or a marked line stands the playhead
  before the first move of its line and pauses. When no move is played for
  the line, the playhead stays and the window says so. No neighbouring line
  is taken.
- **The listing** marks the line at the playhead with `>` and a frame, not
  with the fill of the selection, and scrolls to it when it leaves the view.
- **The tool** is an outline at its radius, flat or ball, seen by the eye
  that traced the picture and placed where that picture is cut to. It is
  drawn over the stock, so it does not show where the stock hides it. It
  shows no length, taper, corner radius, shank or holder.
- **Material, not a verdict.** With no part model the march has no target
  and classes every pixel "not judged", so the picture is grey with no
  deviation colours. A rapid removes material like a feed: the finding,
  not the picture, says it is wrong. Fixtures and the machine are not drawn.
- **A refused program** (a move the play seed cannot place, or an indexed A
  section) keeps its findings and result; the pane gives the refusal in
  full. The seed reads the program inside the same before-and-after read as
  the check.

Provenance: our own transport and camera (textbook spherical coordinates
and pinhole projection) over the sim crate's playback and preview.
