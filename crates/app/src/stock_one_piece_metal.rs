//! More answers to the question which setup the metal in a setup comes from (#9946). The first answer is the one of
//! `stock_one_piece`: the last cut of any kind. In doubt the post is held, so each answer here is a reading of its
//! own beside that one, and it can only add a row:
//!
//! - **The last step of the simulation** (`stock_sim::steps`), in the whole program, where the simulation goes from one
//!   machine to the same one. It leaves a torch, a wire and a jet out, and a cut at the other copies of a pattern
//!   folder only. The body that it brings in is the one of the step.
//! - **The last step, and the last cut of any kind, in the program of one machine.** The setups of the other machines
//!   are not there, also not on the way: the block of a setup is a new one against the one before it on that machine.
//!   The simulation gives no body past a change of machine, and what was in a vise can still be there when the program
//!   comes back to it.
//!
//! Each reading is whole: no two of them are mixed. In most programs all answers are one.
//! Provenance: our own rule.

use flecs_ecs::prelude::World;

use super::rows::start_from_own;
use super::{Said, metal_in};
use crate::setup_mount::machine_of;
use crate::setup_stock::{self, StockSource};
use crate::stock_sim::route;
use crate::stock_sim::steps::{Step, operations, setups};

/// For each setup, the one that the metal in it is of, and whether the page starts a block there.
pub(super) type Reading = Vec<(Option<String>, bool)>;

/// Each reading that is another one than the one in `said`. `takes`: as if this setup took over what is before it.
/// `picks`: as if these had their own stock picked, as in `said`. On a machine alone a pick counts where that setup is
/// there, and against the setup before it there.
pub(super) fn others(world: &World, said: &[Said], takes: Option<&str>, picks: &[usize]) -> Vec<Reading> {
    let ops = operations(world);
    let names: Vec<String> = said.iter().map(|s| s.setup.clone()).collect();
    let machines: Vec<_> = names.iter().map(|n| machine_of(world, Some(n))).collect();
    let machine = |name: &String| names.iter().position(|n| n == name).map(|i| &machines[i]);
    let same = |said: &[Said]| said.iter().map(|s| (s.metal_of.clone(), s.starts)).collect::<Reading>();
    let picked = |name: &str| picks.iter().any(|i| names[*i] == name);
    let own = |name: &str| takes != Some(name) && (picked(name) || setup_stock::stored(world, name) == Some(StockSource::Own));
    // A setup that takes over has the metal of the setup before it.
    let into = |cut: usize, at: usize| match takes == Some(names[at].as_str()) {
        true if cut + 1 >= at => Some(names[cut].clone()),
        true => Some(names[route::new_block_on_the_way(world, &names, cut, at - 1).unwrap_or(cut)].clone()),
        false => metal_in(world, &names, cut, at),
    };
    // The whole program, with the way of the simulation. Its first block is the one of the first setup.
    let steps = places(&ops, &names);
    let mut whole = said.to_vec();
    for (at, s) in whole.iter_mut().enumerate() {
        let of = source(&steps, at).and_then(|cut| into(cut, at)).filter(|of| machine(of) == Some(&machines[at]));
        s.metal_of = of.or_else(|| s.metal_of.take());
        // What another machine has in its vise is not the block here, also where the page says so.
        s.starts |= at > 0 && machines[at] != machines[at - 1];
    }
    start_from_own(&mut whole, picks);
    let (mut alone, mut cuts) = (same(said), same(said));
    for first in (0..said.len()).filter(|i| machines.iter().position(|m| *m == machines[*i]) == Some(*i)) {
        let on: Vec<usize> = (0..said.len()).filter(|i| machines[*i] == machines[first]).collect();
        let here: Vec<String> = on.iter().map(|i| names[*i].clone()).collect();
        let steps = places(&ops, &here);
        let new = |at: usize| own(&here[at]) && !setup_stock::same_hold(world, &here[at - 1], &here[at]);
        let metal = |cut: usize, at: usize| (!own(&here[at])).then(|| here[(cut + 1..=at).rev().find(|i| new(*i)).unwrap_or(cut)].clone());
        for (at, i) in on.iter().enumerate() {
            // The page puts a setup on the block of the one before it. Where that one is on another machine, the block
            // here is the one of the setup before it on this machine.
            let past = at > 0 && on[at - 1] + 1 < *i;
            let page = || (past && !own(&here[at]) && setup_stock::between(world, &here[at - 1], &here[at]) != StockSource::Own).then(|| here[at - 1].clone());
            let starts = said[*i].starts || past || at == 0;
            alone[*i] = (source(&steps, at).map_or_else(page, |cut| metal(cut, at)), starts);
            cuts[*i] = (on[..at].iter().rposition(|j| !said[*j].cuts.is_empty()).map_or_else(page, |cut| metal(cut, at)), starts);
        }
    }
    let mut out: Vec<Reading> = Vec::new();
    for mut reading in [same(&whole), alone, cuts] {
        // Only a cut goes through metal. A setup without one, that no cut takes metal from, keeps the answer of `said`,
        // so that the setups after it are not joined to a block that nothing cuts. Not an answer from another machine:
        // that block is not in this vise.
        let from: Vec<Option<String>> = reading.iter().map(|r| r.0.clone()).collect();
        for (i, s) in said.iter().enumerate().filter(|(_, s)| s.cuts.is_empty() && takes != Some(s.setup.as_str()) && !from.contains(&Some(s.setup.clone()))) {
            if s.metal_of.as_ref().is_none_or(|of| machine(of) == Some(&machines[i])) {
                reading[i].0.clone_from(&s.metal_of);
            }
        }
        if reading != same(said) && !out.contains(&reading) {
            out.push(reading);
        }
    }
    out
}

/// The steps of a program of the setups `of` only, by their places.
fn places(ops: &[Step], of: &[String]) -> Vec<usize> {
    let its = ops.iter().filter(|op| op.setup.as_ref().is_some_and(|s| of.contains(s)));
    setups(its).into_iter().filter_map(|s| of.iter().position(|n| n == s)).collect()
}

/// The setup that the stock in the one at `at` starts from: the last step before it. With all steps after it that is the
/// first setup, as the simulation does.
fn source(steps: &[usize], at: usize) -> Option<usize> {
    let late = at > 0 && !steps.is_empty() && steps.iter().all(|step| *step > at);
    steps.iter().copied().take_while(|step| *step < at).last().or(late.then_some(0))
}
