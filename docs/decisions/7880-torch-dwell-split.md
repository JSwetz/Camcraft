## #7880 - Torch dwell text lives beside the torch dwell law

**Decided.** The label, the `.cnc` line and the parse of `Record::TorchDwell`
call `cnc_torch::dwell`. That module was already the home of `TorchLaw::dwell`.
`cnc.rs` keeps the enum arm and one call for each of the three. The engine
arm that fires `onTorchDwell` stays in `engine.rs`: it drives the script,
and `TorchLaw::dwell` already refuses a dark torch or a script with no hook.
The one-line map in `mod.rs` stays: it builds the enum value that `cnc.rs`
owns.

**Why.** The counted review of #6746 asked for this split. `cnc.rs` was
1188 lines and grew again for the dwell text. The move makes `cnc.rs`
shorter. `cnc_torch.rs` stays at 396 lines (`pub mod dwell` adds no line).

**Dropped.** A new module next to `torch_dwell_word` in `camcraft-cl`. The
review names `cnc_torch/dwell.rs`, and the word and the parse already live
in `cl::torch_dwell`. Moving them again would split one record across a
third crate.

**Change later.** A later split can move the engine arm into `dwell.rs` if
`engine.rs` must shrink. That arm needs the script host, so it is not the
same move.
