//! The rows of `stock_one_piece`: the ones by its own reading, then what the other readings add (#9946). A setup can
//! be compared with two others then, so a material that ends one row can make the other one. This says which stocks
//! need it together.
//! Provenance: our own rule.

use flecs_ecs::prelude::World;

use super::words::{list, verb};
use super::{Piece, Said, differing, metal, read, reference, roots, silent, split};
use crate::{setup, stock_material};
use crate::tools::WorkMaterial;

/// Each piece of the program by one reading, also one with no row.
pub(super) fn all(mut said: Vec<Said>) -> Vec<Piece> {
    let of = roots(&said);
    for i in 0..said.len() {
        said[i].shared_with = (0..said.len()).find(|j| of[*j] != of[i] && said[*j].stock == said[i].stock).map(|j| said[j].setup.clone());
    }
    split(&said).into_iter().map(Piece).collect()
}

/// The piece of `setup`, where that one states no material and another setup of the piece does, also
/// while nothing cuts there yet.
#[must_use]
pub fn beside(world: &World, setup: Option<&str>) -> Option<Piece> {
    // Most documents end here, before the walk.
    let its = setup::effective(world, setup).filter(|_| stock_material::in_force(world, setup).is_none())?;
    if !setup::names(world).iter().any(|n| stock_material::of_setup(world, Some(n)).is_some()) {
        return None;
    }
    // By the last cut alone: the other readings of a hold do not change this line.
    all(read(world)).into_iter().find(|p| p.0.iter().any(|s| s.setup == its) && reference(&p.0).is_some())
}

/// The pieces with a row by the reading in `said`, and then each one by `more` that says something new.
pub(super) fn rows(said: &[Said], more: &[metal::Reading]) -> Vec<Piece> {
    let found = |said: Vec<Said>| all(said).into_iter().filter(|p| p.is_held() || !p.silent().is_empty()).collect::<Vec<_>>();
    let mut out = found(said.to_vec());
    for reading in more {
        let new: Vec<Piece> = found(with_metal(said, reading)).into_iter().filter(|p| !p.pairs().iter().all(|pair| out.iter().any(|q| q.pairs().contains(pair)))).collect();
        out.extend(new);
    }
    out
}

impl Piece {
    /// What it says: each setup that differs with the one of [`Self::against`], or for a warning each silent one.
    pub(super) fn pairs(&self) -> Vec<(&str, Option<&str>)> {
        if !self.is_held() {
            return self.silent().into_iter().map(|s| (s.setup.as_str(), None)).collect();
        }
        self.differing().into_iter().map(|s| (s.setup.as_str(), self.against(s).map(|of| of.setup.as_str()))).collect()
    }

    /// The materials that need more stocks than the ones of the piece, and the setups whose own stock is not enough
    /// ([`Said::not_own`]), by all readings.
    pub(super) fn limits(&self, world: &World, said: &[Said], more: &[metal::Reading], before: &[Piece]) -> (Vec<(WorkMaterial, String)>, Vec<String>) {
        // With one reading the stocks of the piece are enough.
        let needs = self.materials().into_iter().filter(|_| !more.is_empty()).filter_map(|m| Some((m, self.needs(m, said, more, before)?))).collect();
        let each: Vec<usize> = (1..self.0.len()).filter(|i| self.0[*i].can_own).collect();
        let ends = |at: &[usize]| {
            let at: Vec<usize> = said.iter().enumerate().filter(|(_, s)| at.iter().any(|i| self.0[*i].setup == s.setup)).map(|(i, _)| i).collect();
            let mut picked = said.to_vec();
            start_from_own(&mut picked, &at);
            // The own stock ends a hold also where a warning is left, as in `agree_after`.
            let after = rows(&picked, &metal::others(world, &picked, None, &at));
            self.stays(&after, before).iter().all(|p| self.is_held() && !p.is_held())
        };
        let alone = self.others().into_iter().filter(|i| !ends(&[*i])).map(|i| self.0[i].setup.clone());
        (needs, alone.chain((!ends(&each)).then(String::new)).collect())
    }

    /// The pieces of `after` that are about a setup of this one, or have a pair that `before` has not: an answer to this
    /// row has to end each row of the setups in it.
    fn stays<'a>(&self, after: &'a [Piece], before: &[Piece]) -> Vec<&'a Piece> {
        let (its, old): (Vec<_>, Vec<_>) = (self.pairs(), before.iter().flat_map(Self::pairs).collect());
        after.iter().filter(|p| p.pairs().iter().any(|pair| its.iter().any(|(setup, _)| *setup == pair.0) || !old.contains(pair))).collect()
    }

    /// Do the pieces agree when each setup of `at` starts from its own stock? For a warning also: no warning.
    pub(super) fn agree_after(&self, at: &[usize]) -> bool {
        let mut said = self.0.clone();
        start_from_own(&mut said, at);
        split(&said).iter().all(|part| differing(part).is_empty() && (self.is_held() || silent(part, true).is_empty()))
    }

    /// The own stock of the setup at `i` ends it, by each reading.
    pub(super) fn ends_with(&self, i: usize) -> bool {
        self.agree_after(&[i]) && !self.0[0].not_own.contains(&self.0[i].setup)
    }

    /// The setups whose stocks all need `material`, where the ones of the piece ([`Self::to_change`]) are not
    /// enough: this piece stays in `rows`, or another one comes, by one of the readings.
    fn needs(&self, material: WorkMaterial, said: &[Said], more: &[metal::Reading], before: &[Piece]) -> Option<String> {
        let mut on: Vec<&str> = self.to_change(material).into_iter().map(|s| s.stock.as_str()).collect();
        let enough = on.len();
        loop {
            let state = |s: &Said| Said { material: if on.contains(&s.stock.as_str()) { Some(material) } else { s.material }, ..s.clone() };
            let after = rows(&said.iter().map(state).collect::<Vec<_>>(), more);
            let bad = self.stays(&after, before);
            let names: Vec<&str> = bad.into_iter().flat_map(|p| &p.0).filter(|s| s.material != Some(material)).map(|s| s.setup.as_str()).collect();
            let new: Vec<&str> = said.iter().filter(|s| names.contains(&s.setup.as_str()) && !on.contains(&s.stock.as_str())).map(|s| s.stock.as_str()).collect();
            if new.is_empty() {
                break;
            }
            on.extend(new);
        }
        // One stock for two setups is stated one time, at the first of them.
        let all: Vec<&Said> = said.iter().filter(|s| on.contains(&s.stock.as_str()) && s.material != Some(material)).collect();
        let (first, also): (Vec<&Said>, Vec<&Said>) = all.iter().copied().partition(|s| all.iter().find(|t| t.stock == s.stock) == Some(s));
        let bare: Vec<&Said> = first.iter().copied().filter(|s| s.block.is_none()).collect();
        let mut words = list(&first);
        if !bare.is_empty() {
            words += &format!(" ({} {} a stock first)", list(&bare), verb(&bare, "needs", "need"));
        }
        if !also.is_empty() {
            words += &format!(" (one of them is the stock of {} too)", list(&also));
        }
        (on.len() > enough).then_some(words)
    }
}

/// `said` with the metal of another reading.
fn with_metal(said: &[Said], reading: &metal::Reading) -> Vec<Said> {
    said.iter().zip(reading).map(|(s, (of, starts))| Said { metal_of: of.clone(), starts: *starts, ..s.clone() }).collect()
}

/// Each setup of `at` starts from its own stock.
pub(super) fn start_from_own(said: &mut [Said], at: &[usize]) {
    let names: Vec<String> = said.iter().map(|s| s.setup.clone()).collect();
    for i in at {
        (said[*i].starts, said[*i].metal_of) = (true, None);
        // In another hold it is a new block, and that one comes into the setups after it. In the same
        // hold the body of before still does, past a setup without a cut.
        let past = |s: &Said| s.metal_of.as_ref().is_some_and(|name| names[..*i].contains(name));
        if said[*i].turned {
            said[i + 1..].iter_mut().filter(|s| past(s)).for_each(|s| s.metal_of = Some(names[*i].clone()));
        }
    }
}
