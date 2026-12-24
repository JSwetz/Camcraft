//! The 3D playback of a checked program (#2587), with no UI: the play
//! seed as a scene, the playhead on it and the eye. It shows material;
//! it judges nothing.
//! Provenance: our own model over `play_seed` and the sim crate's moves.

use camcraft_sim::cl::Move;
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::play::PlayInputs;

use crate::play_seed::PlaySeed;

mod camera;
mod engine;
mod render;
mod transport;
pub use camera::Camera;
pub use engine::Engine;
pub use render::{Picture, Shot, Tracer, trace};
pub use transport::{FACTORS, SPEED, Transport};

/// The most cells of the stock box that the picture is cut in: a finer
/// grid takes seconds to draw. The check keeps its own cell.
const CELLS: f64 = 1.0e6;

/// The tool at the playhead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tool {
    pub tip: Point3,
    pub radius: f64,
    pub ball: bool,
}

impl Tool {
    /// The lines that draw the tool from `camera`: its end, its two sides
    /// and a ring `6 * radius` up. The tool's length is not known here.
    #[must_use]
    pub fn outline(&self, camera: &Camera) -> Vec<Vec<Point3>> {
        let Some(eye) = camera.preview() else { return Vec::new() };
        let (p, r, side) = (self.tip, self.radius, eye.right);
        // The height of the lowest full circle.
        let low = if self.ball { r } else { 0.0 };
        let top = 6.0 * r;
        let turn = |i: u32, of: u32| (f64::from(i) * std::f64::consts::TAU / f64::from(of)).sin_cos();
        let ring = |z: f64| (0..=48).map(|i| turn(i, 48)).map(|(s, c)| Point3::new(p.x + r * c, p.y + r * s, p.z + z)).collect();
        let at = |a: f64, z: f64| Point3::new(p.x + side.x * a, p.y + side.y * a, p.z + z);
        let mut lines: Vec<Vec<Point3>> = vec![ring(low), ring(top), vec![at(-r, low), at(-r, top)], vec![at(r, low), at(r, top)]];
        if self.ball {
            lines.push((24..=48).map(|i| turn(i, 48)).map(|(s, c)| at(r * c, r + r * s)).collect());
        }
        lines
    }
}

/// The playhead on a program.
#[derive(Debug)]
pub struct Playback {
    /// What the sim crate cuts.
    inputs: PlayInputs,
    /// The NC line of each move.
    lines: Vec<usize>,
    /// Each move with its tool's radius and whether it is a ball.
    moves: Vec<(Move, f64, bool)>,
    pub transport: Transport,
    /// Why the last jump to a line did not move the playhead.
    note: Option<String>,
}

fn length(mv: &Move) -> f64 {
    let arc = mv.arc.and_then(|a| a.length(mv.from, mv.to));
    arc.unwrap_or_else(|| {
        let d = mv.to - mv.from;
        (d.x * d.x + d.y * d.y + d.z * d.z).sqrt()
    })
}

fn point(mv: &Move, f: f64) -> Point3 {
    mv.arc.and_then(|a| a.point_at(mv.from, mv.to, f)).unwrap_or_else(|| {
        let lerp = |a: f64, b: f64| a + (b - a) * f;
        Point3::new(lerp(mv.from.x, mv.to.x), lerp(mv.from.y, mv.to.y), lerp(mv.from.z, mv.to.z))
    })
}

fn bounds(facets: &[Triangle]) -> (Point3, Point3) {
    let mut points = facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let first = points.next().unwrap_or(Point3::ZERO);
    points.fold((first, first), |(lo, hi), p| {
        (
            Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z)),
            Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z)),
        )
    })
}

impl Playback {
    #[must_use]
    pub fn new(seed: PlaySeed) -> Self {
        let PlaySeed { mut inputs, lines } = seed;
        let moves: Vec<(Move, f64, bool)> =
            inputs.ops.iter().flat_map(|op| op.moves.iter().map(|mv| (*mv, op.radius, op.ball))).collect();
        let transport = Transport::new(moves.iter().map(|(mv, ..)| length(mv)).collect());
        let (lo, hi) = bounds(&inputs.stock_facets);
        inputs.cell = inputs.cell.max(((hi.x - lo.x) * (hi.y - lo.y) * (hi.z - lo.z) / CELLS).cbrt());
        Self { inputs, lines, moves, transport, note: None }
    }

    /// The side of a cell of the picture, in mm.
    #[must_use]
    pub fn cell(&self) -> f64 {
        self.inputs.cell
    }

    /// The NC line of each move.
    #[must_use]
    pub fn lines(&self) -> &[usize] {
        &self.lines
    }

    /// The inputs of the worker that cuts.
    #[must_use]
    pub fn inputs(&self) -> &PlayInputs {
        &self.inputs
    }

    /// The box of the uncut stock.
    #[must_use]
    pub fn bounds(&self) -> (Point3, Point3) {
        bounds(&self.inputs.stock_facets)
    }

    /// The NC line of the move that the playhead stands on, `None` at the end.
    #[must_use]
    pub fn line(&self) -> Option<usize> {
        self.lines.get(self.transport.at()).copied()
    }

    /// The tool `frac` of the way along move `at`, or at the end of the
    /// last move.
    #[must_use]
    pub fn tool_at(&self, at: usize, frac: f64) -> Option<Tool> {
        let (mv, radius, ball, f) = match self.moves.get(at) {
            Some((mv, radius, ball)) => (mv, *radius, *ball, frac),
            None => {
                let (mv, radius, ball) = self.moves.last()?;
                (mv, *radius, *ball, 1.0)
            }
        };
        Some(Tool { tip: point(mv, f), radius, ball })
    }

    /// What to say over a picture with `drawn` moves cut while the paused
    /// playhead is elsewhere: a long jump takes seconds to cut.
    #[must_use]
    pub fn behind(&self, drawn: usize) -> Option<String> {
        let (at, total) = (self.transport.at(), self.transport.total());
        let late = !self.transport.playing() && drawn != at;
        late.then(|| format!("Still cutting: this picture has {drawn} of {total} moves, not {at}"))
    }

    /// Why the last [`Playback::seek_line`] did not move the playhead.
    #[must_use]
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// Pause, and stand before the first move of NC line `line`. With no
    /// line, or a line that no move is played for, the playhead stays and
    /// [`Playback::note`] says why: no neighbouring line is taken.
    pub fn seek_line(&mut self, line: Option<usize>) {
        self.transport.pause();
        let at = line.and_then(|l| self.lines.iter().position(|have| *have == l));
        self.note = match (line, at) {
            (_, Some(at)) => {
                self.transport.seek(at);
                None
            }
            (Some(l), None) => Some(format!("Line {l} has no played move: the playhead did not move.")),
            (None, None) => Some("This finding names no line of the program: the playhead did not move.".to_owned()),
        };
    }

    /// Forget the note, when the playhead is moved by hand.
    pub fn clear_note(&mut self) {
        self.note = None;
    }
}
