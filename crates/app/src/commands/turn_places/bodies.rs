//! #8605: a part that is tagged as a fixture moves with the fixture commands
//! (a move, a turn, a place on a plate, an edit of what it stands on). An
//! operation can still cut it: a soft jaw is cut in one setup and holds the
//! part in the next. So these moves carry the places of its operations too.
//!
//! An operation on the stock cuts the body too: its places belong to the part
//! in the stock ([`part_in`]).
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::castings::{in_castings, made_from, shares, sunk_for};
use super::in_block::{Moved, lies_in, share_in_each};
use super::source_profiles;
use crate::model;
use crate::operation::SrcRef;
use crate::schema::{Location, Operation};
use crate::setup_align::alignment;
use crate::stock::StockShape;

/// A vise or a plate that CamCraft made. An imported vise can be a part too:
/// nothing in the document says which one it is. A soft jaw or a block (an
/// accessory), a mod-vise jaw and an extruded profile are cut to fit a part, so
/// they can be the part too: they are not read here, and their move asks
/// ([`part_in`]).
pub(super) fn is_workholding(world: &World, body: &str) -> bool {
    let def = model::find_by_name(world, body).and_then(|e| crate::fixture::def_of(world, &e));
    def.is_some_and(|d| d.vise.is_some() || d.plate.plate.is_some())
}

/// The part that the places of an operation belong to. The move of a body,
/// the paste and the load all ask here, so a tag hides the part from none.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Part {
    One(String),
    /// Nothing shows which body it is: each tagged body that can be it.
    Unknown(Vec<String>),
}

/// The operation cuts a tagged body, or not: only the user can say it.
pub const LOOSE: &str = "the part of this operation was moved, or it is a different one now: check the places, then confirm the review";

/// It stands beside `REPICK`: a new list of holes answers that note, and says
/// nothing of the other places.
pub(super) fn ask(notes: &mut Vec<String>) {
    if !notes.iter().any(|n| n == LOOSE) {
        notes.insert(0, LOOSE.to_owned());
    }
}

/// The part in a stock: the model it is made from, else the only part of the
/// document (as `MoveModel` reads it).
///
/// A tagged body is a fixture by the word of the user. It is never read as the
/// part from where it stands: a clamp can lie in the block, sink into it or
/// touch it, as a part can. So where no body without a tag lies in the stock
/// and a tagged one is there, the part is unknown: its move carries nothing,
/// and the operations on the stock ask for a check. The same holds for the body
/// that a stock was made from: a fixture command moves no stock.
pub(super) fn part_in(world: &World, name: &str) -> Part {
    let Some(stock) = model::find_by_name(world, name) else { return Part::Unknown(Vec::new()) };
    if let Some(StockShape::FromModel { source }) = model::stock_def_of(world, &stock) {
        return if tagged_now(world, &source) { Part::Unknown(vec![source]) } else { Part::One(source) };
    }
    let (tagged, parts): (Vec<_>, Vec<_>) = model::model_entities(world).into_iter().partition(|(_, e)| model::is_fixture(world, e));
    let fixtures: Vec<_> = tagged.into_iter().filter(|(n, _)| !is_workholding(world, n)).collect();
    if fixtures.is_empty() || parts.iter().any(|(_, e)| lies_in(world, e, name, &stock)) {
        return match parts.as_slice() {
            [(only, _)] => Part::One(only.clone()),
            _ => Part::Unknown(Vec::new()),
        };
    }
    Part::Unknown(fixtures.into_iter().chain(parts).map(|(n, _)| n).collect())
}

/// The stocks that say which part an operation on `SrcRef::Stock` cuts: the one
/// that names it, and a second one that can disagree.
///
/// A setup that takes what the setup before it leaves cuts the carried stock,
/// and can have no stock entity of its own (#8878). A carry that the simulation
/// refuses still names its stock here, because the places of the operation belong
/// to its part. A carried box can name no part, or the wrong one. The block of the
/// setup itself still can, so it is read too: a move that only the second stock
/// goes with is a question. A block left over from a body that has no share of the
/// carried box says nothing of what is cut (#8952). A DXF profile is different: it
/// lies on the stock of its own setup (`sketch::stock_face`).
pub(super) fn standing_stocks(world: &World, setup: Option<&str>) -> (String, Option<String>) {
    let own = crate::setup::stock_entity_name(world, setup);
    let Some(carried) = carried_stock(world, setup).filter(|c| *c != own) else { return (own, None) };
    if crate::setup::stock_entity(world, setup).is_none() {
        return (carried, None);
    }
    let left_over = made_from(world, &own).is_some_and(|body| !tagged_now(world, &body) && !share_in_each(world, &body, &carried));
    if left_over || made_from(world, &carried).is_some() || names_none(world, &own) { (carried, Some(own)) } else { (own, Some(carried)) }
}

/// The stock where the carry into the setup starts.
pub(super) fn carried_stock(world: &World, setup: Option<&str>) -> Option<String> {
    let (origin, _) = crate::setup_stock::walk_carried_origin(world, setup, false)?;
    crate::setup::stock_entity(world, Some(&origin)).map(|_| crate::setup::stock_entity_name(world, Some(&origin)))
}

/// The bodies without a tag that have a share of the stock.
pub(super) fn parts_with_share(world: &World, stock: &str) -> Vec<String> {
    let parts = model::model_entities(world).into_iter().filter(|(_, e)| !model::is_fixture(world, e));
    parts.map(|(n, _)| n).filter(|n| shares(world, n, stock, Moved::Nothing)).collect()
}

/// The bodies without a tag in the carried box of an operation on the stock, where
/// the box names no part. The block of its setup can name a different body, so
/// [`can_cut`] can be without them (#8952).
pub(super) fn in_carried_box(world: &World, op: &Operation) -> Vec<String> {
    let carried = carried_stock(world, op.setup.as_deref()).filter(|n| op.src == SrcRef::Stock && names_none(world, n));
    carried.map_or_else(Vec::new, |n| parts_with_share(world, &n))
}

/// Whether nothing says which part is in the stock.
fn names_none(world: &World, stock: &str) -> bool {
    matches!(part_in(world, stock), Part::Unknown(list) if list.is_empty())
}

/// The one entity that the operation has as its source: the stock, or the
/// body or the stock that its picks are on. `None` for picks on several.
pub(super) fn source_of(world: &World, op: &Operation, setup: Option<&str>) -> Option<String> {
    match &op.src {
        SrcRef::Entity(n) => Some(n.clone()),
        SrcRef::Selection(items) => {
            let first = items.first()?;
            items.iter().all(|i| i.entity == first.entity).then(|| first.entity.clone())
        }
        SrcRef::Stock => Some(standing_stocks(world, setup).0),
    }
}

/// The stock that is the source of the operation, by itself or by a face.
fn stock_of(world: &World, op: &Operation, setup: Option<&str>) -> Option<String> {
    let name = source_of(world, op, setup)?;
    let is_stock = || model::find_by_name(world, &name).is_some_and(|e| model::stock_def_of(world, &e).is_some());
    (op.src == SrcRef::Stock || is_stock()).then_some(name)
}

/// The body that the places of the operation belong to: its one source, or
/// the part in its stock.
pub(super) fn part_of(world: &World, op: &Operation, setup: Option<&str>) -> Part {
    match stock_of(world, op, setup) {
        Some(stock) => part_in(world, &stock),
        None => source_of(world, op, setup).map_or(Part::Unknown(Vec::new()), Part::One),
    }
}

/// The part of a copy at its paste. It is the part of the copy, also when it
/// has a tag now or has left its stock. A stock made from another model names
/// its own.
pub(super) fn part_now(world: &World, op: &Operation, copied: &Part) -> Part {
    let Part::One(name) = copied else { return copied.clone() };
    let setup = op.setup.as_deref();
    let stock = stock_of(world, op, setup);
    let source = stock.as_ref().and_then(|n| made_from(world, n));
    if stock.is_none() || source.is_some_and(|source| &source != name) || model::find_by_name(world, name).is_none() {
        return part_of(world, op, setup);
    }
    copied.clone()
}

/// The bodies that an operation can cut, and where each one lay at the copy. A
/// body that lies elsewhere at the paste asks, with a tag or without one: no
/// place of the operation is read, so none can be forgotten.
#[derive(Clone)]
pub(super) struct Lay {
    bodies: Vec<(String, Option<Location>)>,
    /// The stocks that the operation cuts, as they were: another setup gives
    /// another one, and a stock can change in its setup.
    stocks: Vec<StockNow>,
    /// The bodies that are in these stocks.
    held: Vec<String>,
    /// The other bodies whose move asks, and where each one lay: the tagged ones
    /// of [`super::castings::stocks_of`], those in the carried box ([`cuts_unnamed`]) and those in a
    /// casting ([`in_castings`]).
    others: Vec<(String, Option<Location>)>,
    /// Where each body of the document lay, and whether it had a tag: one that was away
    /// from the stock can be in it at the paste (#9754).
    all: Vec<((String, Option<Location>), bool)>,
    /// Those of `bodies` and `others` with a tag, and whether the setup held the
    /// part turned.
    tagged: Vec<String>,
    turned: bool,
    /// The fixtures with a share of these stocks: the operation can cut one that
    /// has no tag at the paste.
    beside: Vec<String>,
}

/// A stock by its name, its shape and its place.
type StockNow = (String, StockShape, Location);

pub(super) fn stock_at(world: &World, name: &str) -> Option<(StockShape, Location)> {
    let e = model::find_by_name(world, name)?;
    Some((model::stock_def_of(world, &e)?, model::transform_of(world, &e).unwrap_or_default()))
}

/// The bodies that an operation can cut: its sources, and for a stock the part
/// in it. With several parts nothing shows which one, so each of them counts.
pub(super) fn can_cut(world: &World, op: &Operation) -> Vec<String> {
    let mut names = Vec::new();
    for source in naming_sources(world, op) {
        if stock_at(world, &source).is_none() {
            names.push(source);
            continue;
        }
        match part_in(world, &source) {
            Part::One(name) => names.push(name),
            Part::Unknown(list) if list.is_empty() => {
                let parts = model::model_entities(world).into_iter().filter(|(_, e)| !model::is_fixture(world, e));
                names.extend(parts.map(|(name, _)| name));
            }
            Part::Unknown(list) => names.extend(list),
        }
    }
    names
}

impl Lay {
    pub(super) fn of(world: &World, op: &Operation) -> Self {
        let names = can_cut(world, op);
        let stocks: Vec<_> = sources(world, op).into_iter().filter_map(|n| { let (shape, at) = stock_at(world, &n)?; Some((n, shape, at)) }).collect();
        let held = names.iter().filter(|n| in_stocks(world, n, &stocks)).cloned().collect();
        let at = |n: String| { let at = lies(world, &n); (n, at) };
        let fixtures: Vec<_> = model::model_entities(world).into_iter().filter(|(_, e)| model::is_fixture(world, e)).map(|(n, _)| n).collect();
        let mut others: Vec<_> = fixtures.iter().filter(|n| stocks.iter().any(|(stock, ..)| sunk_for(world, op, n, stock, Moved::Nothing))).cloned().map(at).collect();
        let castings = in_castings(world, op, |_| Moved::Nothing).into_iter().filter(|n| !tagged_now(world, n));
        others.extend(in_carried_box(world, op).into_iter().chain(castings).map(at));
        let bodies: Vec<_> = names.into_iter().map(at).collect();
        let tagged = bodies.iter().chain(&others).map(|(n, _)| n).filter(|n| tagged_now(world, n)).cloned().collect();
        let turned = alignment(world, op.setup.as_deref()).is_some();
        let beside = fixtures.into_iter().filter(|n| stocks.iter().any(|(stock, ..)| super::tag::has_share(world, n, stock))).collect();
        let all = model::model_entities(world).into_iter().map(|(n, _)| { let tag = tagged_now(world, &n); (at(n), tag) }).collect();
        Self { bodies, stocks, held, others, all, tagged, turned, beside }
    }

    /// A tag moves a body too, in a setup that holds the part turned (#8877).
    pub(super) fn moved(&self, world: &World, op: &Operation) -> bool {
        let turned = self.turned || alignment(world, op.setup.as_deref()).is_some();
        let untagged = |n: &String| model::find_by_name(world, n).is_some_and(|e| !model::is_fixture(world, &e));
        self.bodies.iter().chain(&self.others).any(|(name, at)| lies(world, name) != *at || turned && self.tagged.contains(name) != tagged_now(world, name))
            || turned && self.beside.iter().any(untagged)
            || self.brought_in(world, op)
    }

    /// Whether a body came into the stock of the copy since then (#9754), by a move or by
    /// a tag. A block of the same shape is the same one, also in another setup: a setup
    /// that holds the part turned has its own one at another place. It can have a second
    /// stock beside the carried one, so one of them is enough.
    fn brought_in(&self, world: &World, op: &Operation) -> bool {
        let now = Self::of(world, op);
        let same = now.stocks.iter().map(|s| &s.0).eq(self.stocks.iter().map(|s| &s.0))
            || now.stocks.iter().any(|s| self.stocks.iter().any(|copied| copied.1 == s.1));
        let turned = self.turned || now.turned;
        let was_there = |body: &(String, Option<Location>)| self.all.iter().any(|(b, tag)| b == body && (!turned || *tag == tagged_now(world, &b.0)));
        same && now.others.iter().any(|body| !was_there(body))
    }

    /// Whether the operation can cut a different body where it goes, and no
    /// part says how its places get there: the part is known on one side only,
    /// or on none, or it is not in the stock that is there now.
    pub(super) fn differs(&self, world: &World, op: &Operation, copied: &Part, now: &Part) -> bool {
        let there = Self::of(world, op);
        // An equal block at the same place is the same one, also in another
        // setup. With no body in the old one, nothing says what the new one is.
        let same = there.stocks.iter().map(|s| (&s.1, &s.2)).eq(self.stocks.iter().map(|s| (&s.1, &s.2)));
        let left = !same && !there.stocks.is_empty() && (self.held.is_empty() || self.held.iter().any(|b| !in_stocks(world, b, &there.stocks)));
        match (copied, now) {
            // The places went from the one part to the other.
            (Part::One(a), Part::One(b)) if a != b => false,
            (Part::One(_), Part::One(_)) => left,
            (Part::One(_), Part::Unknown(_)) => true,
            (Part::Unknown(_), _) => left || !self.bodies.iter().all(|(name, _)| there.bodies.iter().any(|(other, _)| name == other))
                // A part in the carried box of the copy that cannot be cut there.
                || self.others.iter().any(|(name, _)| !self.tagged.contains(name) && !there.bodies.iter().chain(&there.others).any(|(other, _)| name == other)),
        }
    }
}

fn in_stocks(world: &World, body: &str, stocks: &[StockNow]) -> bool {
    stocks.iter().any(|(name, ..)| in_stock(world, body, name))
}

/// Whether the stock is made from the body, or the body lies in it.
fn in_stock(world: &World, body: &str, name: &str) -> bool {
    let (Some(e), Some(stock)) = (model::find_by_name(world, body), model::find_by_name(world, name)) else { return false };
    match model::stock_def_of(world, &stock) {
        Some(StockShape::FromModel { source }) => source == body,
        _ => lies_in(world, &e, name, &stock),
    }
}

fn lies(world: &World, name: &str) -> Option<Location> {
    model::find_by_name(world, name).map(|e| model::transform_of(world, &e).unwrap_or_default())
}

/// The [`sources`]. Of two stocks under one operation, the one that names a part
/// says it. A block left over from another body does not ([`standing_stocks`]).
pub(super) fn naming_sources(world: &World, op: &Operation) -> Vec<String> {
    let mut from = sources(world, op);
    if op.src == SrcRef::Stock {
        let none = names_none(world, &standing_stocks(world, op.setup.as_deref()).0);
        from.retain(|s| names_none(world, s) == none);
    }
    from
}

/// The entities that the source of an operation names itself.
pub(super) fn picked(op: &Operation) -> Vec<String> {
    match &op.src {
        SrcRef::Stock => Vec::new(),
        SrcRef::Entity(n) => vec![n.clone()],
        SrcRef::Selection(items) => items.iter().map(|i| i.entity.clone()).collect(),
    }
}

/// Each entity that the operation cuts by its source. A DXF profile lies on
/// the stock of the setup, so its stock is one too.
pub(super) fn sources(world: &World, op: &Operation) -> Vec<String> {
    let mut names = picked(op);
    if op.src == SrcRef::Stock {
        let (named, second) = standing_stocks(world, op.setup.as_deref());
        names.extend(std::iter::once(named).chain(second));
    }
    if !source_profiles(world, &op.src).is_empty() {
        names.push(crate::setup::stock_entity_name(world, op.setup.as_deref()));
    }
    names.sort_unstable();
    names.dedup();
    names
}

/// Whether the operation cuts the fixture `body`, or one of the stocks that it
/// can be the part of. Its move asks for a check of each such operation, with a
/// stored place or not: the stock, a typed height and the work offset stay.
pub(super) fn cuts(world: &World, op: &Operation, body: &str, stocks: &[String]) -> bool {
    sources(world, op).iter().any(|n| n == body || stocks.contains(n))
}

/// Whether the places of the operation can come from the part `body` (#8811): it
/// cuts the body, or a stock that is made from it or from no model. A stock that is
/// made from another model (a casting) counts when the body has a share of it.
pub(super) fn places_from(world: &World, op: &Operation, body: &str) -> bool {
    let holds = |stock: &str| made_from(world, stock).is_none_or(|source| source == body || shares(world, body, stock, Moved::Nothing));
    sources(world, op).iter().any(|n| n == body || (stock_at(world, n).is_some() && holds(n)))
}

/// Whether the operation cuts one of `stocks` ([`super::castings::unnamed_stocks`]), and no other
/// stock under it names its part. A block of the setup can name the wrong one of
/// the bodies in the carried box (#8952). So the move of each of them asks, also
/// when the places go along with it.
pub(super) fn cuts_unnamed(world: &World, op: &Operation, stocks: &[String], goes_along: bool) -> bool {
    let carried = || carried_stock(world, op.setup.as_deref()).filter(|n| op.src == SrcRef::Stock && stocks.contains(n));
    naming_sources(world, op).iter().any(|n| stocks.contains(n))
        || carried().is_some_and(|n| !goes_along || parts_with_share(world, &n).len() > 1)
}

pub(super) fn tagged_now(world: &World, body: &str) -> bool {
    model::find_by_name(world, body).is_some_and(|e| model::is_fixture(world, &e))
}

/// Whether the operation is on a stock and its part is a fixture now: a move of
/// it since the copy carries no place.
pub(super) fn on_stock_of_fixture(world: &World, op: &Operation, part: &Part) -> bool {
    matches!(part, Part::One(name) if tagged_now(world, name)) && stock_of(world, op, op.setup.as_deref()).is_some()
}
