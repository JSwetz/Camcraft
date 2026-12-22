## #6761 - per-chain Boundary side of a closed sketch contour: where the pin lives

**Decided:** the new pin (`boundary_containment_reads_each_closed_chains_own_side`)
goes in a new module `crates/app/tests/contour_dxf_sketch/closed_chain_overrides.rs`,
and the per-chain Reverse pin of #6847
(`per_chain_reverse_flips_cut_direction_of_closed_chain`) moves there from
the suite root, unchanged. The pin uses Tool containment On, an Inside R8
chain and an Outside R6 chain, and asserts that each ring's arc ends lie on
the drawn circle.

**Why:** the suite root `contour_dxf_sketch.rs` was 460 lines; a new test
there would grow a file that is already past the 400-line rule. The move
makes it 424 lines and keeps both per-chain override pins together.
Containment On is the setting where the per-chain side changes the ring of
an Inside chain by two tool radii (R8 to R4), so the read is plain and the
mutation is far outside any tolerance.

**Dropped:** the review NIT of #6733 (wrap the three long statements of the
per-chain branch of `contour_sketch.rs`). That file is 397 lines; the wrap
would take it past 400 for a style change, and the issue made it
conditional on the file staying near 400 lines. Also dropped: Containment
Inside, where the Inside chain's correct ring equals the ring with no
Boundary setting, which reads less clearly.

**Cost to change later:** none; tests only.
