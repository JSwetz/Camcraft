//! A DXF whose outline is broken: which operation refuses it, and where (#9556,
//! #9574, #9580).
//!
//! A whole profile or a picked layer is cut by its closed outlines. An outline
//! that is open would be cut on its line, into the part, and an outline that
//! the chainer could not chain would be missing from the program. Both are
//! refused. A chain that is picked by itself is the user's statement that it is
//! an open run, so it is cut on its line - but not when it is open only because
//! import left out short pieces at its ends, and not when it lost a part there.
//!
//! A closed chain inside a broken outline has no sure `Side::Auto`: the nesting
//! does not know that outline, so a hole reads as an outside. It is refused
//! too, and an explicit side is the way out.
//!
//! Provenance: our own reading of our own sketch chains; no vendor material.

use std::hash::{DefaultHasher, Hasher};
use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::geo2d::Point2;
use crate::geometry::sketch_chains::{outline_faults, ChainError, ChainId, LeftOut, OutlineFault, Unsure};
use crate::machining2d::{GenError, Side};
use crate::script::dxf::unit_word;
use crate::sketch_data::SketchData;

use super::{ChainOverride, ChainSide, FeatureSel, OpParams, SrcRef};

/// An operation that cuts the outlines of a drawing, with what decides if it
/// takes an open run.
#[derive(Clone, Copy)]
pub(super) enum Cut<'a> {
    Plasma,
    /// With its rows: a run with the side Left or Right is stated as a run.
    Contour(&'a [ChainOverride]),
    /// Has no side for each chain: a run is stated by its pick only.
    Laser,
    /// Refuses each open chain itself (`chamfer_sketch`), with [`open_ends`].
    Chamfer,
}

impl<'a> Cut<'a> {
    fn of(params: &'a OpParams) -> Option<Self> {
        match params {
            OpParams::PlasmaProfile(_) => Some(Self::Plasma),
            OpParams::Contour { chain_overrides, .. } => Some(Self::Contour(chain_overrides)),
            OpParams::LaserProfile(_) => Some(Self::Laser),
            OpParams::Chamfer2D { .. } => Some(Self::Chamfer),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Plasma => "plasma profile",
            Self::Contour(_) => "2D Contour",
            Self::Laser => "laser profile",
            Self::Chamfer => "2D Chamfer",
        }
    }

    /// How `src` takes the geometry of `fault`; `None` when it does not, or
    /// when the fault is an open run that the user stated as one.
    fn takes(self, src: &SrcRef, name: &str, fault: &OutlineFault) -> Option<How> {
        let (layer, chain) = match fault {
            OutlineFault::Lost { layer, .. } => (layer, None),
            OutlineFault::Open { .. } if matches!(self, Self::Chamfer) => return None,
            OutlineFault::Open { layer, chain, .. } => (layer, Some(*chain)),
        };
        let left_out = matches!(fault, OutlineFault::Open { left_out: Some(_), .. });
        if let (Self::Contour(rows), Some(id), false) = (self, chain, left_out)
            && rows.iter().any(|o| o.entity == name && o.chain == id && matches!(o.side, Some(ChainSide::Left | ChainSide::Right)))
        {
            return None;
        }
        let SrcRef::Selection(items) = src else {
            return matches!(src, SrcRef::Entity(_)).then_some(How::Drawing);
        };
        let of_profile = || items.iter().filter(|g| g.entity == name).map(|g| &g.feature);
        if chain.is_some_and(|id| of_profile().any(|f| matches!(f, FeatureSel::SketchChain(c) if *c == id))) {
            return left_out.then_some(How::Picked);
        }
        of_profile().any(|f| matches!(f, FeatureSel::SketchLayer(l) if l == layer)).then_some(How::Drawing)
    }
}

/// How the source takes a chain or a piece of the drawing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// With the whole profile, or with its layer.
    Drawing,
    /// As a chain that is picked by itself.
    Picked,
}

/// Salt the stamp `h` of an operation that is refused for a broken outline. Its
/// cache from before the refusal can hold the wrong program, so it reads Stale;
/// each other operation keeps its stamp.
pub(super) fn stamp_salt(world: &World, src: &SrcRef, params: &OpParams, h: &mut DefaultHasher) {
    let Some(cut) = Cut::of(params) else { return };
    if refuse_broken_outline(world, src, cut).is_err() {
        let salt: &[u8] = if matches!(cut, Cut::Plasma) { b"plasma-broken-outline-9556" } else { b"dxf-broken-outline-9574" };
        h.write(salt);
    }
    if has_unsure_side(world, src, params) {
        h.write(b"dxf-unsure-auto-side-9580");
    }
}

/// Refuse the first fault of the outlines that `src` takes.
pub(super) fn refuse_broken_outline(world: &World, src: &SrcRef, cut: Cut) -> Result<(), GenError> {
    for name in crate::sketch_model::source_profiles(world, src) {
        let Some((_, sketch)) = crate::sketch::find(world, &name) else {
            continue;
        };
        let data = &sketch.data;
        let faults = outline_faults(data.primitives(), data.chains(), data.join_tolerance())
            .map_err(|e| GenError::Invalid(format!("DXF profile '{name}' cannot be checked for broken outlines: {e}")))?;
        let mut taken = faults.iter().filter_map(|f| Some((f, cut.takes(src, &name, f)?)));
        let Some((fault, how)) = taken.next() else {
            continue;
        };
        let more = match taken.count() {
            0 => String::new(),
            1 => " One more place has a fault.".to_owned(),
            n => format!(" {n} more places have a fault."),
        };
        let text = Place::of(data).text(data, &name, fault, how, cut);
        return Err(GenError::Invalid(format!("{}: {text}{more}", cut.word())));
    }
    Ok(())
}

/// Where the open chain `id` of the profile `name` ends, as one sentence.
pub(super) fn open_ends(world: &World, name: &str, id: ChainId) -> Option<String> {
    let (_, sketch) = crate::sketch::find(world, name)?;
    let data = &sketch.data;
    let faults = outline_faults(data.primitives(), data.chains(), data.join_tolerance()).ok()?;
    faults.iter().find_map(|fault| match fault {
        OutlineFault::Open { chain, layer, left_out } if *chain == id => {
            let gap = Place::of(data).gap(data, id, *left_out);
            Some(format!("On layer '{layer}' of DXF profile '{name}', {gap}"))
        }
        _ => None,
    })
}

/// What to do about an unsure side, for an operation with a side on each chain.
/// 2D Chamfer has one side only and changes this text.
pub(super) const SIDE_WAY_OUT: &str = "repair the outline in the drawing, or set a per-chain side override";

/// Asks for each chain if its Auto side is sure. It keeps the last drawing, so
/// a walk of a profile looks it up one time.
#[derive(Default)]
pub(super) struct AutoSides(Option<(String, Arc<SketchData>)>);

impl AutoSides {
    /// Why the nesting of the closed chain `id` of the profile `name` gives no
    /// sure side; `None` when it does.
    pub(super) fn unsure(&mut self, world: &World, name: &str, id: ChainId) -> Option<String> {
        if self.0.as_ref().is_none_or(|(last, _)| last != name) {
            let (_, sketch) = crate::sketch::find(world, name)?;
            self.0 = Some((name.to_owned(), sketch.data.clone()));
        }
        let (_, data) = self.0.as_ref()?;
        unsure_role(data, id)
    }
}

/// Why the nesting of the closed chain `id` of the drawing `data` is not sure;
/// `None` when it is.
pub(crate) fn unsure_role(data: &SketchData, id: ChainId) -> Option<String> {
    Some(match data.unsure_roles().of(id)? {
        Unsure::Inside { layer, at } => {
            let place = Place::of(data);
            format!("it stands in a broken outline on layer '{layer}', at {} (drawing coordinates, {})", place.at(at), place.unit)
        }
        Unsure::Unread(e) => format!("the drawing cannot be checked for broken outlines: {e}"),
    })
}

/// Whether an operation reads the Auto side of a chain that has no sure one.
fn has_unsure_side(world: &World, src: &SrcRef, params: &OpParams) -> bool {
    let rows: &[ChainOverride] = match params {
        OpParams::PlasmaProfile(op) => &op.chain_overrides,
        OpParams::Contour { side: Side::Auto, chain_overrides, .. } => chain_overrides,
        OpParams::Chamfer2D { side: Side::Auto, .. } => &[],
        _ => return false,
    };
    let any = |name: &String| crate::sketch::find(world, name).is_some_and(|(_, s)| !s.data.unsure_roles().is_empty());
    if !crate::sketch_model::source_profiles(world, src).iter().any(any) {
        return false;
    }
    let (mut sides, mut found) = (AutoSides::default(), false);
    let _ = super::contour_sketch_pick::visit_src_chains(world, src, |name, _, chain, _| {
        found |= chain.is_closed()
            && !rows.iter().any(|o| o.entity == name && o.chain == chain.id() && o.side.is_some())
            && sides.unsure(world, name, chain.id()).is_some();
        Ok(())
    });
    found
}

/// Writes places and lengths in the unit of the drawing, so that the user finds
/// them in the program that made it.
struct Place {
    unit: String,
    mm: f64,
    decimals: usize,
    tolerance: f64,
}

impl Place {
    fn of(data: &SketchData) -> Self {
        let unit = data.units().applied;
        let mm = unit.millimeters_per_unit();
        // About a micron in each unit: 3 decimals of a millimetre, 4 of an inch.
        let decimals = (mm.log10().round() + 3.0).clamp(0.0, 9.0) as usize;
        Self { unit: unit_word(unit), mm, decimals, tolerance: data.join_tolerance() }
    }

    fn number(&self, mm: f64) -> String {
        let text = format!("{:.*}", self.decimals, mm / self.mm);
        // A rounded -0 is 0.
        match text.strip_prefix('-') {
            Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.')) => rest.to_owned(),
            _ => text,
        }
    }

    fn at(&self, p: Point2) -> String {
        format!("X{} Y{}", self.number(p.x), self.number(p.y))
    }

    /// Two points of the drawing, with its unit.
    fn span(&self, from: Point2, to: Point2) -> String {
        format!("from {} to {} (drawing coordinates, {})", self.at(from), self.at(to), self.unit)
    }

    fn pieces(&self, n: usize) -> String {
        let (word, are) = if n == 1 { ("piece", "is") } else { ("pieces", "are") };
        format!("Import left out {n} {word} there that {are} shorter than the join tolerance ({:.3} mm)", self.tolerance)
    }

    /// Where the open chain `id` is open: at the pieces that import left out,
    /// else at the nearest other end.
    fn gap(&self, data: &SketchData, id: ChainId, left_out: Option<LeftOut>) -> String {
        let between = left_out.filter(|l| l.between);
        let Some((from, to)) = between.map(|l| (l.from, l.to)).or_else(|| data.chains().gap_of(id)) else {
            return "it is open.".to_owned();
        };
        let gap = (from.x - to.x).hypot(from.y - to.y);
        let left_out = between.map(|l| format!(" {}.", self.pieces(l.pieces))).unwrap_or_default();
        format!("it is open {}, a gap of {} {} ({gap:.3} mm).{left_out}", self.span(from, to), self.number(gap), self.unit)
    }

    fn text(&self, data: &SketchData, name: &str, fault: &OutlineFault, how: How, cut: Cut) -> String {
        match fault {
            OutlineFault::Lost { layer, at, error } => format!(
                "DXF profile '{name}' has an outline on layer '{layer}' that cannot be cut, and the program would leave it out: \
                 at {} (drawing coordinates, {}) {}. Repair the drawing there.",
                self.at(*at),
                self.unit,
                why(error)
            ),
            OutlineFault::Open { layer, left_out: Some(l), .. } if how == How::Picked && !l.between => format!(
                "DXF profile '{name}' has an open run on layer '{layer}' that lost a part at its end, {}. {}, and the program \
                 would leave that part out. Draw that part as one line, or delete these pieces.",
                self.span(l.from, l.to),
                self.pieces(l.pieces)
            ),
            OutlineFault::Open { chain, layer, left_out } => {
                let way_out = match (how, cut) {
                    (How::Picked, _) => "",
                    (How::Drawing, _) if left_out.is_some() => "",
                    // The rings give the laser its sides, so they are picked too.
                    (How::Drawing, Cut::Laser) => {
                        " If it is a slit or a line to cut or mark, pick each such run by itself, and pick the closed outlines of the part."
                    }
                    (How::Drawing, _) => " To cut this run on its line, pick it by itself.",
                };
                format!(
                    "DXF profile '{name}' has a line or an outline on layer '{layer}' that is not closed: {} \
                     The cut would go along the line, into the part. Close the gap in the drawing.{way_out}",
                    self.gap(data, *chain, *left_out),
                )
            }
        }
    }
}

/// What stands at the place of lost geometry.
fn why(error: &ChainError) -> String {
    match error {
        ChainError::Branch { degree, .. } => format!("{degree} curve ends meet, and an outline cannot branch"),
        ChainError::SelfCrossing { .. } => "the outline crosses or touches itself".to_owned(),
        ChainError::ZeroArea => "the outline encloses no area".to_owned(),
        ChainError::DegenerateSegment { .. } => "all the pieces are shorter than the join tolerance".to_owned(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    //! The stamp entry of an unsure side. A cache that was made before the entry has none, so an
    //! operation that reads no unsure side must get none, or its good program reads Stale.
    use super::*;
    use crate::commands::{Command, DxfOptions, ImportDxf, SetStock};
    use crate::operation::{seed_params, GeoSel, OpType};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn a_stated_side_has_no_entry_for_an_unsure_side() {
        let world = crate::world::new_world();
        SetStock::new(&world, StockShape::Box { dx: 200.0, dy: 200.0, dz: 10.0 }, Location::default()).expect("stock").apply(&world);
        // A ring that is open at the top, and a hole in it.
        let dxf = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nARC\n8\nouter\n10\n50\n20\n50\n40\n40\n50\n100\n51\n80\n\
                    0\nCIRCLE\n8\nholes\n10\n50\n20\n50\n40\n10\n0\nENDSEC\n0\nEOF\n";
        ImportDxf::from_bytes(&world, None, "ring.dxf", dxf, &DxfOptions::default()).expect("dxf").apply(&world);
        let (_, sketch) = crate::sketch::find(&world, "ring").expect("the profile");
        let id = sketch.data.chains().closed[0].id;
        let src = SrcRef::Selection(vec![GeoSel { entity: "ring".into(), feature: FeatureSel::SketchLayer("holes".into()) }]);
        let row = |side| vec![ChainOverride { entity: "ring".into(), chain: id, side, reverse: false }];
        let contour = |rows: Vec<ChainOverride>| {
            let mut params = seed_params(OpType::Contour.ordinal());
            if let OpParams::Contour { chain_overrides, .. } = &mut params {
                *chain_overrides = rows;
            }
            params
        };
        for rows in [Vec::new(), row(None)] {
            assert!(has_unsure_side(&world, &src, &contour(rows)), "the hole reads its Auto side");
        }
        let stated = contour(row(Some(ChainSide::Inside)));
        assert!(!has_unsure_side(&world, &src, &stated));
        let digest = |params: &OpParams| {
            let mut h = DefaultHasher::new();
            stamp_salt(&world, &src, params, &mut h);
            h.finish()
        };
        assert_eq!(digest(&stated), DefaultHasher::new().finish(), "no entry at all");
    }
}
