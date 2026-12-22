## #7434 - A 2D Contour takes a negative wall stock on drawn chains

**What was decided**

1. A 2D Contour accepts a negative `stock_to_leave`. The tool centre
   then runs `tool radius + stock_to_leave` off the chain, so the wall
   is cut that far past the drawn chain (an undersize wall: a slip fit,
   a known tool deflection, a drawn edge cleaned up). Zero and positive
   values do not change.
2. The value must leave the tool centre off the chain: a value of minus
   the tool radius or less is refused by name
   (`machining2d::wall_stock_refusal`). The command door asks it against
   the mounted tool when an operation is made, edited, retyped or
   re-tooled; the generator asks it again at Generate.
3. A negative wall stock is cut on drawn chains only (DXF, SVG and
   sketch chains) and on the stock outline. On any other source (a
   model, picked model edges, the whole model section) the command door
   refuses it by name when the operation is made, edited or retyped
   (`contour_sketch_open::whole_source_refusal`, the door that already
   refuses Inside on a whole section), and Generate refuses it again
   where the source reads a part solid, for a file written past the
   door. There the depth ladder, the open-run
   clearance and the gouge check read the part's own walls with the
   stock to leave as one allowance for the wall and the floor; a
   negative allowance would move the floor into the part too, and the
   check would report the undersize wall as a gouge. Support there needs
   a wall allowance apart from the floor allowance in those laws; that
   is a separate change.
4. Control compensation programs the undersize wall: a closed ring's
   programmed contour is the chain offset by the signed allowance with
   mitred joins (`Region::offset_mitre`, limit 1000 x the allowance), so
   a sharp corner stays sharp as at 0 mm and the control rounds it
   itself. The limit squares off only a corner under 0.115 degrees, and
   such a corner already needs edges over 1000 tool radii at 0 mm. The
   default limit of `offset_sharp` (2, so corners under 60 degrees were
   squared) is unchanged for its other callers. A
   sided open chain's programmed wall stands on the material side of the
   chain (`open_wall_at_leave`), in the order of the 0 mm wall. The
   control still adds the whole tool radius.
5. A drawn chain can lie over a part model that the setup keeps. The
   solid laws that judge a kept part (the keep and containment laws of
   Generate, its neighbour-part law, and the kept-part re-judge of
   verify) read the wall stock clamped at 0: a negative value moves the
   wall off the drawn chain, never the allowance on a kept part. A cut
   into a kept part is a gouge at -1.5 mm as at 0, and an undersize wall
   on a chain that is the part's own outline is flagged by Generate
   (unsafe) and blocked by verify alike. The same clamp holds in a 3+2
   frame. A drawn chain cannot carry a tilt (the door refuses a 3+2 op
   on a DXF profile), but the stock outline can, and that case is
   pinned. With no part model loaded (the
   issue's use case) nothing changes.
6. The floor allowance (`floor_stock`) and every other operation's
   `stock_to_leave` keep their own rules. The V2 contour planner still
   refuses any stock to leave other than 0 (#7774).
7. No project-file version step. The key is not new: an older build
   reads the negative value as it is, and its generator refuses it by
   name ("stock to leave must not be negative"). It never cuts a
   different wall in silence.

**Why**

The issue's shop plans use a negative wall stock of 0.01 to 0.1 mm on
contours of drawn profiles; each such operation stopped at the door. A drawn chain
is not itself a part solid, and the offset law already takes a signed
distance; a part model kept in the same setup is still judged at 0 or
more (item 5), so the undersize wall never widens its gouge allowance.
Item 3 keeps the model sources honest until their laws separate the
wall from the floor.

**Considered and dropped**

- Accept the negative value on model sources too and let the gouge
  check report the undersize wall: a reported gouge that the user asked
  for hides a real one, and the floor would move with the wall.
- Refuse a negative wall stock whenever the setup keeps a part model:
  it would also refuse an undersize wall on a drawn chain well clear of
  the part. The clamp of item 5 keeps that case and still judges the
  part at 0.
- Round offset joins for the programmed contour at a negative value:
  it rounds a sharp concave corner that the control then cannot reach,
  so control compensation refused every such corner.
- Bound the value by a fixed number (for example -1 mm) instead of the
  tool radius: the radius is the real limit of the offset law.

**Cost to change later**

Small. Model sources need a wall allowance apart from the floor
allowance in the depth ladder (`contour_depth::ladder`), the whole-model
slices and the open-run clearance, and a gouge check that reads the
shifted wall; then the refusal of item 3 goes away. Files written with a
negative value stay readable.

**Provenance**

Published CAM practice (a negative wall allowance, bounded so that the
tool radius plus the allowance stays above zero). No vendor text.
