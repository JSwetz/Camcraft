//! Deviate and traced-stock simulation actions: arming the program material
//! simulation, keeping the viewport's traced stock field in sync with the
//! playback head, and formatting the Deviate and machine-limit readouts.
//!
//! Provenance: split from `crate::actions` along the Deviate/simulation domain
//! seam (#8814); pure refactor with no behaviour change.

use crate::state::State;

/// Ribbon Inspect > Deviate (M2.3 stage B): arm or disarm the program
/// material sim. Arming runs the whole program - ops in posting order,
/// `stock_sim::simulate_document` walking `posting::program_ops`, so
/// what gets judged is exactly what would post - and stores the
/// verdict as view state (AGENTS.md's exemption, like `Sim`'s playhead:
/// never a command, never saved, retired by a document switch). The
/// simulation reads the world and writes nothing to it; a refusal
/// leaves the cell dark and the status line says why.
pub(crate) fn toggle_deviate(state: &mut State) {
    state.field_view = None; // either way, the old traced stock retires
    if state.program_sim.is_some() {
        state.program_sim = None;
        *state.status = String::from("deviate off");
        return;
    }
    match camcraft_app::stock_sim::simulate_document(&state.world) {
        Ok(sim) => {
            let u = state.units(); state.clear_reason("Deviate");
            *state.status = crate::program_readout::program_readout(&sim, u); // #7052: the off-part clause too
            // The machine's vote joins the verdict when a machine is
            // mounted (stage C) - the clause law lives in `machine_vote`.
            if let Some(vote) = machine_vote(&state.world) {
                *state.status += &vote;
            }
            if let Some(note) = camcraft_app::stock_sim::carry_engine_note() {
                *state.status += &format!(" - {note}"); // #1168: never silent
            }
            state.program_sim = Some(sim);
            state.doc_version += 1; // the sheet is a new GPU part
        }
        Err(err) => {
            state.program_sim = None;
            state.fail("Deviate", "deviate refused", err.to_string());
        }
    }
}

/// M7.2 B3b + C: the traced viewport stock's field. With Deviate armed
/// and the transport down it is the whole program, walked once per
/// arming; with the transport up it is the playback field cut to the
/// playhead (judged when Deviate is armed too), rebuilt on any document
/// edit. Asked by the GPU-backed shell only (a headless run never pays
/// for a picture it cannot show); a refusal is kept and said on the
/// status line - the sheet stands, named.
pub(crate) fn ensure_field_view(state: &mut State) {
    let playing = state.sim.is_some();
    let judged = state.program_sim.is_some();
    let mode = (playing || judged).then_some((playing, judged, if playing { state.doc_version } else { 0 }));
    if mode != state.field_mode {
        state.field_mode = mode;
        state.field_view = None;
        state.field_play = None;
    }
    if mode.is_none() || matches!(state.field_view, Some(Err(_))) {
        return;
    }
    if !playing {
        if state.field_view.is_none() {
            walk_whole_program(state);
        }
        return;
    }
    if let Err(err) = follow_playhead(state, judged) {
        state.say_once(&format!("simulation shows the uncut stock: {err}"));
        state.field_play = None;
        state.field_view = Some(Err(err));
    }
}

fn walk_whole_program(state: &mut State) {
    match camcraft_app::stock_view::field_view(&state.world) {
        Ok(fv) => {
            if let Some(note) = &fv.target_note {
                *state.status += &format!(" | traced stock unjudged: {note}");
            }
            state.field_view = Some(Ok(std::sync::Arc::new(fv)));
            // The viewer's mesh rides the same view (M13.1 owed): one
            // extraction here, read every frame after.
            crate::machined::prime(state);
        }
        Err(err) => {
            state.say_once(&format!("simulation shows the uncut stock: {err}"));
            state.field_view = Some(Err(err));
        }
    }
}

/// Point the playback worker at the transport's playhead and show its
/// newest picture. Never waits: the worker cuts (and packs) off this
/// thread, and until its first publication the sheet stands.
fn follow_playhead(state: &mut State, judged: bool) -> Result<(), String> {
    use camcraft_app::stock_play::{progress, PlaySeed};
    use camcraft_app::stock_view::DEFAULT_TEXELS;
    if state.field_play.is_none() {
        let seed = PlaySeed::gather(&state.world, judged, DEFAULT_TEXELS)?;
        // #2181: the removal is calculated once before playback, then
        // replayed from keyframes (the transport row shows the progress).
        // #3336: on the GPU layer when the eye can show it (`play_layer`).
        state.field_play = Some(crate::play_layer::spawn(state, seed)?);
    }
    let sc = crate::egui_app::shell::cached_script(state);
    let t = state.sim.as_ref().map_or(0.0, |s| s.t);
    let play = state.field_play.as_ref().ok_or("playback was not built")?;
    // The move under the playhead shows cut as far as the tool is
    // drawn on it (#1516), not only once it completes.
    let (k, f) = match progress(&sc, t) {
        None => (0, 0.0),
        Some(p) => play
            .index()
            .position_at(&p, sc.travelled(t))
            .ok_or_else(|| format!("{} is on the timeline but not in the posting plan", p.op))?,
    };
    play.request_at(k, f);
    if let Some(frame) = play.take() {
        state.field_view = Some(Ok(frame?.view));
    }
    Ok(())
}

/// The machine's vote as a status clause (M2.3 C): `None` when no
/// machine is mounted - the unstated-limit law in document form, so the
/// line never claims a judgment that was made. `check_document` walks
/// the same `program_ops` gate the sim just walked, so the vote is
/// always about exactly what was deviated. It informs; stage D is what
/// makes it gate. Pure, so the ui tests keep its shape without a window.
#[must_use]
pub fn machine_vote(world: &flecs_ecs::prelude::World) -> Option<String> {
    // #388: each machine judges the ops its own setups run; the vote
    // sums them (one machine - the common case - reads as it always did).
    let checks = camcraft_app::posting::machine_checks(world);
    if checks.is_empty() {
        return None;
    }
    let (mut problems, mut more) = (0usize, 0usize);
    let mut notes: Vec<String> = Vec::new();
    for (_, check) in checks {
        match check {
            Ok(c) => {
                problems += c.problems.len();
                more += c.more;
                notes.extend(c.notes);
            }
            Err(err) => return Some(format!("; machine: {err}")),
        }
    }
    // #669: what the machine's kind put outside the check is said, never
    // silently read as "within limits" (a plasma table's Z and rpm).
    let skipped = if notes.is_empty() { String::new() } else { format!(" - not judged: {}", notes.join("; ")) };
    Some(if problems == 0 {
        format!("; machine: within limits{skipped}")
    } else {
        format!("; machine: {problems} limit problem(s){}{skipped}", if more > 0 { format!(" (+{more})") } else { String::new() })
    })
}

/// The Deviate verdict in one line: the clean program says so; a
/// judged-worse program names both truths with their counts, volumes,
/// worst depth and located XY + sim Z - the sentence a user acts on,
/// and the test-pinned string law (`sim_place`'s sibling). Pure, so
/// the ui tests keep its shape without a window.
#[must_use]
pub fn deviate_readout(dev: &camcraft_app::stock_sim::Deviation, unit: camcraft_app::units::Unit) -> String {
    use camcraft_app::geometry::Point3;
    use camcraft_app::units::{len, vol};
    if dev.is_clean() {
        return String::from("deviate: clean - the program meets the model everywhere");
    }
    let at = |p: Option<Point3>| -> String {
        p.map_or_else(
            || "?".to_owned(),
            |q| format!(" at ({}, {}, z {})", len(q.x, unit, 2), len(q.y, unit, 2), len(q.z, unit, 2)),
        )
    };
    let mut s = String::from("deviate:");
    if dev.rest_cells > 0 {
        s += &format!(
            " REST {} cells ({} {}, worst {} {}{})",
            dev.rest_cells,
            vol(dev.rest_volume, unit, 2),
            unit.vol_suffix(),
            len(dev.max_rest, unit, 2),
            unit.suffix(),
            at(dev.max_rest_at)
        );
    }
    if dev.gouge_cells > 0 {
        s += &format!(
            " GOUGE {} cells ({} {}, worst {} {}{})",
            dev.gouge_cells,
            vol(dev.gouge_volume, unit, 2),
            unit.vol_suffix(),
            len(dev.max_gouge, unit, 2),
            unit.suffix(),
            at(dev.max_gouge_at)
        );
    }
    s
}
