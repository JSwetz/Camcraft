//! A stock that is made from a model (a casting) names that model, and not the part
//! in it (#9459, #9722). Here is which bodies are in it, and which stocks a body can
//! be the part of. A move is read at the two places of the body: one that comes into
//! the stock changes what the operation cuts, as one that leaves it does (#9754).
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::bodies::{Part, is_workholding, part_in, parts_with_share, sources, tagged_now};
use super::in_block::{Moved, has_share, is_at_one_of, sinks, sinks_as_carried, sinks_in};
use crate::commands::move_model::aligned_owner;
use crate::model;
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse};
use crate::stock::StockShape;

/// The model that a stock is made from.
pub(super) fn made_from(world: &World, stock: &str) -> Option<String> {
    match model::stock_def_of(world, &model::find_by_name(world, stock)?)? {
        StockShape::FromModel { source } => Some(source),
        _ => None,
    }
}

pub(super) fn shares(world: &World, body: &str, stock: &str, moved: Moved) -> bool {
    model::find_by_name(world, body).zip(model::find_by_name(world, stock)).is_some_and(|(e, block)| has_share(world, &e, stock, &block, moved))
}

/// Whether the solid of the fixture `body` is in the block `stock`. A casting (a
/// stock that is made from a different model) counts too: a soft jaw that one setup
/// cuts out of it is no fixture there, so no other check holds the old program
/// (#9459).
pub(super) fn sunk(world: &World, body: &str, stock: &str, moved: Moved) -> bool {
    let found = model::find_by_name(world, body).zip(model::find_by_name(world, stock));
    found.is_some_and(|(e, block)| made_from(world, stock).is_none_or(|source| source != body) && !is_workholding(world, body) && sinks_in(world, &e, stock, &block, moved))
}

/// [`sunk`], and the same for the block as the setup of the operation takes it from
/// another setup (#9754).
pub(super) fn sunk_for(world: &World, op: &Operation, body: &str, stock: &str, moved: Moved) -> bool {
    sunk(world, body, stock, moved) || sunk_as_carried(world, op, body, stock, moved)
}

fn sunk_as_carried(world: &World, op: &Operation, body: &str, stock: &str, moved: Moved) -> bool {
    let found = model::find_by_name(world, body).zip(model::find_by_name(world, stock)).filter(|_| tagged_now(world, body));
    found.is_some_and(|(e, block)| {
        made_from(world, stock).is_none_or(|source| source != body) && !is_workholding(world, body) && sinks_as_carried(world, op.setup.as_deref(), &e, stock, &block, moved)
    })
}

/// Whether the fixture `body` is in a stock that the operation takes from another setup,
/// where it is now or at the place `to`.
pub(super) fn in_carried_stock(world: &World, op: &Operation, body: &str, to: Location) -> bool {
    sources(world, op).iter().any(|stock| places(Some(to)).any(|moved| sunk_as_carried(world, op, body, stock, moved)))
}

/// The bodies in the castings under the operation, without the castings. A stock that
/// is made from a model names that model, and not the part in it (#9722): a body with
/// a tag counts as in [`sunk`], and one without a tag when it has a share of the stock,
/// as in [`super::bodies::places_from`]. A stock that is made from a fixture is the jaw
/// that is cut, so a part without a tag in it says nothing. `moved` says how a casting
/// goes with the model that it is made from.
pub(super) fn in_castings(world: &World, op: &Operation, moved: impl Fn(&str) -> Moved) -> Vec<String> {
    let castings: Vec<_> = sources(world, op).into_iter().filter_map(|n| made_from(world, &n).map(|source| (n, source))).collect();
    if castings.is_empty() {
        return Vec::new();
    }
    let is_in = |name: &str, tagged: bool| {
        castings.iter().any(|(stock, source)| {
            source != name && if tagged { sunk_for(world, op, name, stock, moved(source)) } else { !tagged_now(world, source) && shares(world, name, stock, moved(source)) }
        })
    };
    model::model_entities(world).into_iter().filter(|(n, e)| is_in(n, model::is_fixture(world, e))).map(|(n, _)| n).collect()
}

/// Whether the operation goes along with `body` on a stock that is made from it, and
/// another body stays that is in that stock before the `step` in the document or
/// after it: the places can belong to that one.
pub(super) fn leaves_one_behind(world: &World, op: &Operation, body: &str, step: Location) -> bool {
    let after = |source: &str| if source == body { Moved::Block(step) } else { Moved::Nothing };
    sources(world, op).iter().any(|n| made_from(world, n).is_some_and(|source| source == body))
        && (!in_castings(world, op, |_| Moved::Nothing).is_empty() || !in_castings(world, op, after).is_empty())
}

/// Whether a casting under the operation is on a fixture when its setup holds the part
/// by `turn`: the fixture stands still. A body without a tag turns with the casting. A
/// stock that is made from a fixture does not turn. The setup can have the casting
/// itself, or take it from another setup.
pub(super) fn turns_onto(world: &World, op: &Operation, turn: Location) -> bool {
    let turns = |stock: &String| made_from(world, stock).is_some_and(|source| !tagged_now(world, &source));
    let castings: Vec<_> = sources(world, op).into_iter().filter(turns).collect();
    let mut bodies = model::model_entities(world).into_iter().filter(|(n, e)| !castings.is_empty() && model::is_fixture(world, e) && !is_workholding(world, n));
    bodies.any(|(_, body)| {
        castings.iter().any(|name| {
            let held = aligned_owner(world, name).unwrap_or_default();
            model::find_by_name(world, name).is_some_and(|stock| is_at_one_of(world, &body, vec![compose(held, inverse(turn))], &stock, sinks))
        })
    })
}

/// The stocks that the fixture `body` can be the part of, where it is now and at the
/// place `to`. A vise or a clamp that stands round the block or against it is the part
/// of none while a part without a tag lies in the stock. A solid that is in the block
/// can be the part also then: a second body in a box does not show that it is what is
/// cut (#8952). A casting names the model that it is made from, and not the part in it
/// ([`sunk`]).
pub(super) fn stocks_of(world: &World, body: &str, to: Option<Location>) -> Vec<String> {
    stocks_where(world, |name| {
        matches!(part_in(world, name), Part::Unknown(list) if list.iter().any(|n| n == body))
            || places(to).any(|moved| sunk(world, body, name, moved))
    })
}

/// The stocks that name no part, and that `body`, which has no tag, can be the
/// part of (#8906), where it is now and at the place `to`: a block with several
/// bodies. `MoveModel` does not move such a block, so the places on it stay behind. A
/// body away from the block is not its part while a different one is there. A casting
/// names the model that it is made from, so each other body with a share of it can be
/// the part (#9722).
pub(super) fn unnamed_stocks(world: &World, body: &str, to: Option<Location>) -> Vec<String> {
    let has_share = |name: &str| places(to).any(|moved| shares(world, body, name, moved));
    stocks_where(world, |name| match part_in(world, name) {
        Part::One(_) => made_from(world, name).is_some_and(|source| source != body) && has_share(name),
        Part::Unknown(list) if !list.is_empty() => list.iter().any(|n| n == body),
        Part::Unknown(_) => has_share(name) || parts_with_share(world, name).is_empty(),
    })
}

fn places(to: Option<Location>) -> impl Iterator<Item = Moved> {
    std::iter::once(Moved::Nothing).chain(to.map(Moved::Body))
}

fn stocks_where(world: &World, can_be: impl Fn(&str) -> bool) -> Vec<String> {
    let stocks = model::named_entities(world).into_iter().filter(|(_, e)| model::stock_def_of(world, e).is_some());
    stocks.map(|(name, _)| name).filter(|name| can_be(name)).collect()
}
