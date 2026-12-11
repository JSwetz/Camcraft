## #6321 - Fanuc lathe post states G code system A and refuses B and C

**Decided.** The machine file states the G code system on
`controller.g_code_system` as `A`, `B` or `C`. Unstated means system A,
which is what every current Fanuc lathe program already writes. The Fanuc
lathe post reads that fact. A post option `gCodeSystem` can name
`machine`, `A`, `B` or `C`. Its default is `machine`. System A keeps the
present words (`G21` or `G20`, `G99`, `G50 S`) and the program header
names system A, parameter 3401 bits 6 and 7 = 0. System B and system C
are refused by name. The program names the system and writes no system A
words. This post does not write system B or system C words. The shipped
turning machine file `assets/machines/lathe.mch` states system A. The
setup sheet prints the same sentence when the machine states a system. A
value other than `A`, `B` or `C` is refused by the key name
`controller.g_code_system`. The key is not one of the file-form facts
that parse and mirror the whole machine. The post reads it from the raw
file, so `lathe.mch` keeps the words the raw door already writes.

**Why.** A system A program uses words that mean something else on system
B and system C. The issue's recommended first step is to name the system
and refuse the other two. Writing the other dialects is a later issue.

**Considered and dropped.** A post option with no machine-file fact.
Generating system B and system C words, and the goldens that would lock
them.

**Cost to change.** A later issue can teach the post the other dialects.
The machine fact and the option stay. The refusal goes away only for a
system whose words the post then writes. The pins are
`lathe_gcode_system` in `crates/post/tests/script_dialects/`.
