//! The cutter shape in the stock check: the atom that cuts the stock, the bands over the
//! flute, and the point of a drill as a rapid reads it. Also the notes on the cutter ends
//! of a T map (#9519).
//! Provenance: the drill point cone and the flute, shank and holder stack are standard
//! machine-tool handbook descriptions; the ring scan is the one of `posed`.

use std::collections::{BTreeMap, BTreeSet};

use camcraft_sim::cl::Move;
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{SimOp, Stock};

use super::args::ToolSpec;
use super::posed::ring_scan;
use super::program::Program;
use super::report::Report;

/// The note on the drill T`n`: how the stock check reads its point.
pub(super) fn point_note(n: u32, angle: f64) -> String {
    format!("T{n}: a drill with a {angle} degree point, cut with its cone; a rapid that does not go straight up reads its full disc (it can only over-report)")
}

/// The cotangent of half the point angle `angle` of a drill, in degrees: the slope of the cone
/// that the stock engine cuts.
pub(super) fn cotangent(angle: f64) -> f64 {
    1.0 / (0.5 * angle).to_radians().tan()
}

/// Whether a drill point of `angle` degrees on a tool of `diameter` draws a cone that the stock
/// engine can cut: the length of the cone is a finite number over 0. Half of a very small angle
/// rounds to 0, and no number holds the length of a cone that is not much wider. The T map and
/// the sim job refuse a tool with no such cone.
pub(super) fn draws_cone(diameter: f64, angle: f64) -> bool {
    let length = 0.5 * diameter * cotangent(angle);
    length.is_finite() && length > 0.0
}

/// The notes on the cutter ends of a T map (#9519), for the tools that the program uses: the
/// point of each drill, and the tools that state no end. Such a tool is cut as a flat end,
/// and a flat end removes the most stock: a later move into the material that the real tool
/// leaves is then read as a move in air.
pub(super) fn end_notes(program: &Program, tools: &BTreeMap<u32, ToolSpec>, report: &mut Report) {
    let used: BTreeSet<u32> = program.sections.iter().filter_map(|s| s.tool).collect();
    let mut unstated = Vec::new();
    for (n, tool) in used.iter().filter_map(|n| tools.get(n).map(|t| (*n, t))) {
        if let Some(angle) = tool.point {
            report.note(&point_note(n, angle));
        } else if !tool.end_stated() && !tool.probe {
            unstated.push(format!("T{n}"));
        }
    }
    if !unstated.is_empty() {
        report.note(&format!(
            "--tools states no cutter end (flat, ball, corner= or point=) for {}: cut as a flat end mill. A drill or a bull nose leaves more material than that, and a move into it is read as a move in air",
            unstated.join(", ")
        ));
    }
}

/// The bands over the flute: (name, radius, height of the band bottom
/// over the tip). `None` where the T map does not state the stack.
pub(super) fn bands(t: &ToolSpec) -> Option<Vec<(&'static str, f64, f64)>> {
    let (flute, holder) = (t.flute?, t.holder?);
    let (shank_d, shank_len) = t.shank.unwrap_or((t.diameter, 0.0));
    let mut out = Vec::new();
    if shank_len > 0.0 {
        out.push(("shank", 0.5 * shank_d, flute));
    }
    out.push(("holder", 0.5 * holder.0, flute + shank_len));
    Some(out)
}

/// The tool of one section as the stock engine cuts it. `point` is the cotangent of a
/// drill's half point angle; the programmed point of a move is the apex of that cone.
#[derive(Clone, Copy)]
pub(super) struct Cutter {
    pub r: f64,
    pub ball: bool,
    pub corner: Option<f64>,
    pub point: Option<f64>,
}

impl Cutter {
    /// The cutter of `tool`, as its T map or its sim job states it.
    pub(super) fn of(tool: &ToolSpec) -> Self {
        Self { r: 0.5 * tool.diameter, ball: tool.ball, corner: tool.corner, point: tool.cone() }
    }
}

/// Cut the pending moves into the stock, and empty the list.
pub(super) fn cut(stock: &mut Stock, pending: &mut Vec<Move>, t: Cutter) -> Result<(), String> {
    if pending.is_empty() {
        return Ok(());
    }
    let op = [SimOp { moves: pending, radius: t.r, ball: t.ball, cone: t.point, corner: t.corner }];
    // A drill keeps its full diameter above its point; a plain cone op would end there.
    let done = if t.point.is_some() { stock.simulate_drill(&op) } else { stock.simulate(&op) };
    done.map_err(|e| e.to_string())?;
    pending.clear();
    Ok(())
}

/// Whether a move goes straight up (or stands), the way a drill leaves its hole.
pub(super) fn straight_up(mv: &Move) -> bool {
    mv.arc.is_none() && (mv.to.x - mv.from.x).abs() <= 1e-9 && (mv.to.y - mv.from.y).abs() <= 1e-9 && mv.to.z >= mv.from.z
}

/// Whether an upright drill with its apex at `p` holds material deeper than `thr`, on a
/// stock that only upright moves have cut: at each radius the drill starts `radius * cot`
/// above the apex, and it reaches `flute_top` over it. `r` is the radius that is read, and
/// `floor` the lowest plane that shows material over the stock bottom.
#[allow(clippy::too_many_arguments)] // the stock and its Z span, the tool and the budget
pub(super) fn point_in_material(
    st: &Stock, p: Point3, (r, cot): (f64, f64), flute_top: f64, z: [f64; 2], floor: f64, thr: f64, reads: &mut usize,
) -> Result<bool, ()> {
    let top = p.z + flute_top;
    if p.z > z[1] || top <= z[0] {
        return Ok(false);
    }
    ring_scan(st.cell(), r, reads, |a, b, radius| {
        let low = p.z + radius * cot;
        if low > z[1] {
            return false;
        }
        let d = st.distance(Point3::new(p.x + a, p.y + b, low.max(floor.min(top))));
        d.is_finite() && d < -thr
    })
}
