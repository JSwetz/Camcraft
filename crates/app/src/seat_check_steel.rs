//! The fixtures of one setup as `seat_check` reads them: record, place, box, outline.
//! Provenance: our own code.

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

use super::carriers;
use crate::accessory::Accessory;
use crate::accessory::mesh::same_facets;
use crate::geometry::Aabb;
use crate::held_stock::{Foot, Plan};
use crate::schema::{FixtureDef, Location};
use crate::{fixture, model};

/// A fixture under judgement.
pub(super) struct Steel {
    pub(super) name: String,
    pub(super) def: FixtureDef,
    pub(super) at: Location,
    /// Its box in the setup. It is wider than a turned fixture: only for heights.
    pub(super) solid: Option<Aabb>,
    /// Its outline from above in its own frame; `None` when it is tilted.
    pub(super) outline: Option<Foot>,
    /// Its steel, where only that says if it can carry.
    pub(super) mesh: Option<FixtureMesh>,
    /// True when the stored `FixtureDef` had `vise` before stripping mismatched sizes.
    pub(super) is_vise: bool,
    /// A vise or an accessory whose mesh is not the one that its sizes make: a model was imported over it.
    pub(super) other_shape: bool,
    /// An accessory or a mod vise jaw whose mesh is not the one that its sizes
    /// make: a model was imported over it. Only `mod_jaw` reads it.
    pub(super) reshaped: bool,
    /// Original `FixtureDef::accessory` when `strip_mismatched_sizes` cleared it,
    /// so `mod_jaw` still distinguishes unreadable nests and reshaped accessories.
    pub(super) stripped_accessory: Option<Accessory>,
}

impl Steel {
    /// Its outline from above: in its own frame, so also for a turned one. The
    /// box in the setup when it is tilted.
    pub(super) fn footprint(&self) -> Option<(Plan, Foot)> {
        let own = Plan::of(&self.at).zip(self.outline);
        own.or_else(|| self.solid.map(|b| (Plan::WORLD, ((b.min.x, b.max.x), (b.min.y, b.max.y)))))
    }
}

/// The outline of a fixture in its own frame.
fn outline_of(world: &World, e: &flecs_ecs::prelude::Entity) -> Option<Foot> {
    let none = (f64::INFINITY, f64::NEG_INFINITY);
    let facets = model::facets_of(world, e)?;
    let points = facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let (x, y) = points.fold((none, none), |(x, y), p| ((x.0.min(p.x), x.1.max(p.x)), (y.0.min(p.y), y.1.max(p.y))));
    (x.0 <= x.1 && y.0 <= y.1).then_some((x, y))
}

/// A mesh whose seat nothing describes: an imported vise, a clamp, a fixture
/// drawn from a profile.
pub(super) fn is_plain(d: &FixtureDef) -> bool {
    d.vise.is_none() && d.plate.plate.is_none() && d.mod_jaw.is_none() && d.accessory.is_none()
}

/// Is the drawn mesh of `e` another one than the sizes of its accessory or of
/// its mod vise jaw make?
fn is_reshaped(world: &World, e: &flecs_ecs::prelude::Entity, def: &FixtureDef) -> bool {
    let drawn = model::facets_of(world, e);
    let drawn = drawn.as_deref().unwrap_or_default();
    let block = def.accessory.as_ref().is_some_and(|a| !a.is_drawn_as(drawn));
    block || def.mod_jaw.as_ref().is_some_and(|j| !j.mesh().is_ok_and(|made| same_facets(&made, drawn)))
}

/// Drop built-in vise or accessory sizes when the entity's mesh does not match
/// them (`!vise_print::built_in`), so an import over a built-in fixture or a
/// legacy saved project reads as an imported fixture in `seat_check` (#9604).
/// `mod_jaw` is kept for `seat_check_mod_jaw`, which reads `reshaped` directly.
fn strip_mismatched_sizes(world: &World, e: &flecs_ecs::prelude::Entity, def: &mut FixtureDef) {
    if (def.vise.is_some() || def.accessory.is_some()) && !crate::vise_print::built_in(world, e) {
        def.vise = None;
        def.accessory = None;
    }
}

/// The workholding of setup `declared`, with the sizes of a shape that is not there any more taken out.
pub(super) fn steel_of(world: &World, declared: Option<&str>) -> Vec<Steel> {
    read_steel(world, declared, true)
}

/// The workholding of setup `declared`, with the sizes of each record as they are, also where a model
/// was imported over them ([`Steel::other_shape`]).
pub(super) fn steel_as_recorded(world: &World, declared: Option<&str>) -> Vec<Steel> {
    read_steel(world, declared, false)
}

fn read_steel(world: &World, declared: Option<&str>, strip: bool) -> Vec<Steel> {
    fixture::tagged(world, declared)
        .into_iter()
        .filter_map(|(n, e)| {
            let mut def = fixture::def_of(world, &e)?;
            let is_vise = def.vise.is_some();
            let reshaped = is_reshaped(world, &e, &def);
            let orig_accessory = def.accessory.clone();
            let other_shape = (is_vise || def.accessory.is_some()) && !crate::vise_print::built_in(world, &e);
            if strip {
                strip_mismatched_sizes(world, &e, &mut def);
            }
            let stripped_accessory = def.accessory.is_none().then_some(orig_accessory).flatten();
            let mesh = (carriers::carry(&def) == carriers::Carry::Unknown)
                .then(|| model::world_facets(world, &e).and_then(|f| FixtureMesh::build(&f).ok()))
                .flatten();
            let at = model::transform_of(world, &e).unwrap_or_default();
            let (solid, outline) = (model::entity_world_aabb(world, &e), outline_of(world, &e));
            Some(Steel { name: n, def, at, solid, outline, mesh, is_vise, other_shape, reshaped, stripped_accessory })
        })
        .collect()
}
