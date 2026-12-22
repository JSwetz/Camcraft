## #7558 - Navigation settings: the mouse wheel options of SolidCraft, and view moves from the keyboard

Date: 2026-12-18. Taken by marcbritten (Claude Code session).

### Context

The wheel always zoomed toward the cursor, 10 % for each notch, in one direction. SolidCraft has four wheel settings, and its SolidWorks mapping reverses the wheel. CamCraft had no keys that turn or zoom the view. The #7549 decision kept the wheel as it was and listed the SolidWorks wheel reverse under Dropped: "Each can come later as its own issue." This is that issue.

### Decision

1. Settings > Navigation gets four settings below "Mouse mapping", with SolidCraft's labels, ids and defaults: "Reverse zoom direction" (`zoom_reverse`, off), "Zoom to the cursor" (`zoom_to_cursor`, on), "Mouse wheel zoom speed" (`wheel_zoom_speed`, 1.00x, 0.25x to 4x in steps of 0.05) and "Smooth wheel zoom" (`smooth_wheel_zoom`, on). The tooltips are our own words. With all four at their defaults, the wheel, the pinch and the drag zoom behave as before. The keys of Decision 5 are new.
2. They are one struct, `WheelPrefs`, in `crates/app/src/prefs.rs`, stored in `prefs.json` as one `wheel` object. The file holds the object only when a value differs from its default. A missing key reads its default. A speed outside 0.25 to 4.0 is clamped when it is read and when it is used. A value of the wrong type makes the whole file unreadable, as for every other key of `prefs.json`.
3. The reach of each setting:

| Input | Reverse zoom direction | Zoom to the cursor | Mouse wheel zoom speed | Smooth wheel zoom |
|---|---|---|---|---|
| Mouse wheel | flips the sign | on: toward the point under the cursor. Off: about the view centre | multiplies the step | on: egui's smoothed delta (as before). Off: this frame's raw line and page events, one step for each line or page |
| Trackpad pinch, Ctrl or Cmd + wheel | flips the sign | as for the wheel | no | no |
| Touch pinch | flips the sign | as for the wheel | no | no |
| Drag zoom | flips the sign, so with the Creo mapping the two flips cancel | no | no | no |
| PageUp, PageDown | no | no (always the view centre) | no | no |

4. The mouse mappings get a `reverse_wheel` flag, which is on for "SolidWorks" only. When a user chooses a mapping on the Navigation page, Reverse zoom direction takes that mapping's flag at that moment. The flag is never applied at load, and the user can change the checkbox afterwards.
5. Keys, while the pointer is over the 3D view, no widget has focus and no popup is open:
   - ArrowLeft, ArrowRight, ArrowUp, ArrowDown turn the view by 15 degrees, or by 90 degrees with Shift. An arrow moves the camera in its direction: ArrowLeft turns the model as an orbit drag to the right does, and ArrowUp as a drag down does. The pitch keeps the orbit's limit, so Shift+ArrowUp can stop short of a quarter turn.
   - PageUp zooms in and PageDown zooms out by a factor of 1.25, about the view centre.
   - An OS key repeat does not move the view again. Each press moves it once.
   - While a simulation plays, the arrows do not move the view. While a simulation is open, PageUp and PageDown stay the simulation's step keys.
   - With Ctrl or Alt held, the arrows do nothing here.
6. The keys are read in `crates/ui/src/egui_app/nav_input/keys.rs`, not in the command table (`panes/table.rs`). The table fires on each OS repeat (`key_pressed` counts repeat events in this egui), and these keys are navigation inputs like the mouse, not commands. A keyboard settings page (#7561) can move them into the table later.

7. `Camera::zoom` limits one call to a factor of 0.5 to 2, so a fast wheel spin at a high speed is capped for each frame. With Smooth wheel zoom off at 4x, one notch in (factor 0.6) and one notch out (factor 1.4) do not cancel. Both come from the camera's step law, which this change keeps.

### Why

- The four settings, the reach and the SolidWorks reverse follow SolidCraft's behaviour, so that a user who changes between the two apps gets the same wheel. The camera's base step stays 10 % for each notch at 1.00x (SolidCraft's base step is smaller), so that the default does not change for CamCraft users.
- The key directions, steps, factor and the rule on key repeat follow SolidCraft's behaviour for the same reason.

### Dropped

- Ctrl+arrows pan, Alt+Left/Right roll, the Plus and Minus zoom keys, and the steady turn while an arrow is held. The issue's "How it should work" names only the arrows and PageUp/PageDown. CamCraft's camera has no roll.
- A number field for the speed. The UI kit has a slider, and SolidCraft shows the speed as a slider.
- Holding the SolidWorks reverse while that mapping is chosen. SolidCraft sets the value once, at the choice.

### Cost to change later

- Low. The wheel law is in `nav_input/wheel.rs` and the keys are in `nav_input/keys.rs`, child modules of `nav_input` (the size budget of `egui_app/mod.rs` does not allow new lines there). The hooks in `shell.rs`, `viewport_trackpad.rs`, `viewport_touch.rs` and `nav_input.rs` are one call each.
