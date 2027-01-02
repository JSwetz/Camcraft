//! The fixtures of one setup as `seat_check` reads them: record, place, box, outline.
//! Provenance: our own code.

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

use super::carriers;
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
    /// A built-in vise or accessory with another solid than its sizes make: a
    /// model was imported over it (#9604). Its sizes still judge it.
    pub(super) other_shape: bool,
    /// An accessory or a mod vise jaw whose mesh is not the one that its sizes
    /// make: a model was imported over it. Only `mod_jaw` reads it.
    pub(super) reshaped: bool,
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

/// The workholding of setup `declared`.
pub(super) fn steel_of(world: &World, declared: Option<&str>) -> Vec<Steel> {
    fixture::tagged(world, declared)
        .into_iter()
        .filter_map(|(n, e)| {
            let def = fixture::def_of(world, &e)?;
            let mesh = (carriers::carry(&def) == carriers::Carry::Unknown)
                .then(|| model::world_facets(world, &e).and_then(|f| FixtureMesh::build(&f).ok()))
                .flatten();
            let at = model::transform_of(world, &e).unwrap_or_default();
            let (solid, outline, reshaped) = (model::entity_world_aabb(world, &e), outline_of(world, &e), is_reshaped(world, &e, &def));
            let other_shape = crate::vise_print::other_solid(world, &e);
            Some(Steel { name: n, def, at, solid, outline, mesh, other_shape, reshaped })
        })
        .collect()
}
