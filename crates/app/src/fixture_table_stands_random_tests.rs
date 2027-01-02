//! Random jobs under an A head with a B table, judged by the A words of the program itself (#10156): no clamp that the
//! tool strikes passes with no message.
//! Provenance: our own kinematics here: the A words are read from the text of the Haas program, the head turns the
//! tool about X by them, the table stands, and the distance from the points of the tool line to a box is worked out
//! directly. Of the laws it uses no code. J. J. Craig, "Introduction to Robotics", ch. 2.

use super::*;

type V = [f64; 3];

/// How many jobs with a program on each of the six machines. `CAMCRAFT_RANDOM_JOBS=600` gives the count of
/// `docs/decisions/10156-standing-table-way.md`.
fn jobs() -> usize {
    std::env::var("CAMCRAFT_RANDOM_JOBS").ok().and_then(|n| n.parse().ok()).unwrap_or(100)
}

const RADIUS: f64 = 3.0;
const LONG: f64 = 40.0;

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.below(10_001) as f64 / 10_000.0
    }

    /// An angle about X over the whole turn: a pole or the pose underneath, near to them, or any one.
    fn angle(&mut self) -> f64 {
        let any = self.within(-180.0, 180.0).round();
        let named = [90.0, -90.0, 180.0, -180.0][self.below(4)];
        let near = named + self.within(-0.01, 0.01);
        [any, any, any, named, near][self.below(5)]
    }

    /// Two to six poses about X: held, a small turn, half a turn, or a new one.
    fn poses(&mut self) -> Vec<f64> {
        let mut poses = vec![self.angle()];
        for _ in 0..1 + self.below(5) {
            let at = poses[poses.len() - 1];
            let next = [at, at + self.within(-20.0, 20.0).round(), at + 180.0, self.angle(), self.angle()][self.below(5)];
            poses.push(if next > 180.0 { next - 360.0 } else { next });
        }
        poses
    }
}

/// The B table without end or with a travel. The A head goes to each side.
fn b_table(travel: Option<(f64, f64)>, rollover: Option<bool>) -> Machine {
    let mut m = crate::pole_swing::tests::with_travel(a_head_b_table(rollover), "A", (-7200.0, 7200.0));
    m.axes.iter_mut().find(|a| a.rotary && a.name == "B").expect("the B").travel = travel;
    m
}

/// The A words of each move in the program, in order. A B word fails: this table stands.
fn a_words(world: &flecs_ecs::prelude::World, m: &Machine, cps: &str, moves: usize) -> Result<Vec<Vec<f64>>, String> {
    use crate::post::{ProgramId, cnc::Record, engine};
    let records = crate::posting::stream_records(world)?;
    let out = engine::run_program_with(cps, &crate::post::machine::mirror(m), &records, &serde_json::Value::Null, &ProgramId::default()).map_err(|e| format!("{e:?}"))?;
    if !out.warnings.is_empty() {
        return Err(out.warnings.join("; "));
    }
    let is_move = |r: &Record| matches!(r, Record::Move(_));
    let mut words = vec![Vec::new(); moves];
    let lines: Vec<&str> = out.program.lines().collect();
    for info in &out.line_map {
        let Some(at) = info.record.filter(|at| records.get(*at).is_some_and(is_move)) else { continue };
        let nth = records[..at].iter().filter(|r| is_move(r)).count();
        for word in lines[info.line].split('(').next().unwrap_or("").split_whitespace() {
            assert!(!word.starts_with('B'), "{}", lines[info.line]);
            if let Some(a) = word.strip_prefix('A') {
                words[nth].push(a.parse().map_err(|_| format!("the word {word}"))?);
            }
        }
    }
    Ok(words)
}

/// The least distance from the tool at head angle `a` over `tip` to the box, and if the box is inside the tool by
/// 0.2 mm or more, between its two ends.
fn gap(tip: V, a: f64, (lo, hi): (V, V)) -> (f64, bool) {
    let (s, c) = a.to_radians().sin_cos();
    let u = [0.0, -s, c];
    let (mut least, mut inside) = (f64::INFINITY, false);
    for i in 0..=80 {
        let up = LONG * f64::from(i) / 80.0;
        let near = [0, 1, 2].map(|k| (tip[k] + up * u[k]).clamp(lo[k], hi[k]));
        let d = [0, 1, 2].map(|k| near[k] - tip[k]);
        let along = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
        let off = |t: f64| (0..3).map(|k| (d[k] - t * u[k]).powi(2)).sum::<f64>().sqrt();
        least = least.min(off(up) - RADIUS);
        inside |= (0.2..LONG - 0.2).contains(&along) && off(along) < RADIUS - 0.2;
    }
    (least, inside)
}

/// What the program does to the steel: Some(true) a strike, Some(false) clear by 0.5 mm or more, None between.
fn strikes(tips: &[(V, V)], words: &[Vec<f64>], steel: (V, V)) -> Option<bool> {
    let mut held = *words.first()?.first()?;
    let (mut least, mut struck) = (f64::INFINITY, false);
    for (at, ((from, to), words)) in tips.iter().zip(words).enumerate() {
        // The head runs through each word of the move, and the tip runs evenly in the angle that is turned. The
        // first word is the pose that the tool comes in on.
        let mut stops = vec![held];
        stops.extend(words.iter().copied().filter(|_| at > 0));
        let whole: f64 = stops.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        if whole == 0.0 {
            stops = vec![held, held];
        }
        let mut done = 0.0;
        for w in stops.windows(2) {
            let turn = w[1] - w[0];
            let share = if whole > 0.0 { turn.abs() / whole } else { 1.0 };
            let n = 1 + (2.0 * turn.abs()).max(60.0 * share).ceil() as usize;
            for i in 0..=n {
                let s = i as f64 / n as f64;
                let tip = [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * (done + share * s));
                let (g, inside) = gap(tip, w[0] + turn * s, steel);
                (least, struck) = (least.min(g), struck || inside);
            }
            done += share;
        }
        held = *stops.last()?;
    }
    if struck { Some(true) } else { (least > 0.5).then_some(false) }
}

#[derive(Debug, Default)]
struct Count {
    found: usize,
    clear: usize,
    /// Struck by the A words, and the gate says nothing.
    missed: usize,
    /// Held, and the A words are clear of the steel.
    held_clear: usize,
    /// The tool passes the steel by less than 0.5 mm, or enters it by less than 0.2 mm.
    near: usize,
    /// The app or the script writes no program, for a reason of its own (a retract through the part).
    no_program: usize,
}

/// The verdict of the fixture laws on random jobs of machine `m`, each judged by its own program.
fn run(m: &Machine, seed: u64, mut each: impl FnMut(&str)) -> Count {
    let mut random = Random(0x1_0156_9846 * seed);
    let cps = saved_before_9901("Haas");
    let mut count = Count::default();
    let (world, mut h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let tool = ToolGeom { radius: RADIUS, nose_radius: 0.0, flute_len: 10.0, shank_radius: RADIUS, shank_len: 10.0, holder_radius: RADIUS, holder_len: 20.0 };
    machine::set(&world, "m.mch", Some(m));
    h.execute(&world, crate::commands::GenerateOperation::new(&world, "OP").expect("generate"));
    let mut job = 0;
    while job - count.no_program < jobs() {
        assert!(job < 10 * jobs(), "too many jobs with no program: {count:?}");
        job += 1;
        let kind = KINDS[random.below(2)];
        let poses = random.poses();
        let mut path = swing(kind, &poses.iter().map(|a| [*a, 0.0]).collect::<Vec<_>>());
        // The tip stays, or goes on a line.
        let walks = random.below(2) == 0;
        for i in 1..path.moves.len() {
            let from = path.moves[i - 1].to;
            let mut by = || if walks { random.within(-12.0, 12.0) } else { 0.0 };
            (path.moves[i].from, path.moves[i].to) = (from, Point3::new(from.x + by(), from.y + by(), from.z + by()));
        }
        // A clamp on the tool at a pose of the path or on the way to the next one, on the one side or on the other. Or
        // beside it, where a turn of the table to B 180 has it, or at any place that the tool can reach.
        let on = random.below(poses.len());
        let next = (on + 1).min(poses.len() - 1);
        let (turn, share) = (poses[next] - poses[on], random.within(0.0, 1.0));
        let turn = [0.0, turn, turn - 360.0 * turn.signum()][random.below(3)];
        let (p, q, up) = (path.moves[on].to, path.moves[next].to, random.within(2.0, 38.0));
        let share = if turn == 0.0 { 0.0 } else { share };
        let p = [p.x + (q.x - p.x) * share, p.y + (q.y - p.y) * share, p.z + (q.z - p.z) * share];
        let (s, c) = (poses[on] + turn * share).to_radians().sin_cos();
        let mut mid = [p[0], p[1] - up * s, p[2] + up * c];
        match random.below(6) {
            0 | 1 => mid = mid.map(|v| v + random.within(-20.0, 20.0)),
            2 => (mid[0], mid[2]) = (-mid[0], -mid[2]),
            3 => mid = p.map(|v| v + random.within(-45.0, 45.0)),
            _ => {}
        }
        let half = [0, 1, 2].map(|_| random.within(0.5, 3.0));
        let (lo, hi) = ([0, 1, 2].map(|k| mid[k] - half[k]), [0, 1, 2].map(|k| mid[k] + half[k]));
        let steel = [FixtureBox { min: Point3::new(lo[0], lo[1], lo[2]), max: Point3::new(hi[0], hi[1], hi[2]) }];
        e.entity_view(&world).set(crate::schema::Toolpath::new(path.clone(), Vec::new()));
        let words = match a_words(&world, m, &cps, path.moves.len()) {
            Ok(words) => words,
            Err(why) => {
                count.no_program += 1;
                each(&format!("{job}: no program: {why}"));
                continue;
            }
        };
        let tips: Vec<(V, V)> = path.moves.iter().map(|mv| ([mv.from.x, mv.from.y, mv.from.z], [mv.to.x, mv.to.y, mv.to.z])).collect();
        let struck = strikes(&tips, &words, (lo, hi));
        let wh = Workholding { a_turn_short: false, turning: &[], fixed: &steel, axis: None, chain: None };
        let said = swept_hits(&world, &op, &path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0), false).map(|(hits, _)| crate::fixture_struck::warned_moves(&hits));
        let held = !said.as_ref().is_ok_and(Vec::is_empty);
        each(&format!("{job}: struck={struck:?} held={held} said={said:?} {kind:?} walks={walks} poses={poses:?} words={words:?} steel={lo:?} {hi:?}"));
        match (struck, held) {
            (None, _) => count.near += 1,
            (Some(true), true) => count.found += 1,
            (Some(true), false) => count.missed += 1,
            (Some(false), true) => count.held_clear += 1,
            (Some(false), false) => count.clear += 1,
        }
    }
    count
}

/// No strike by the A words passes, on one machine.
fn judged(name: &str, m: &Machine, seed: u64) {
    let mut first = None;
    let count = run(m, seed, |row| {
        println!("JOB {name} {row}");
        if first.is_none() && row.contains("struck=Some(true) held=false") {
            first = Some(row.to_owned());
        }
    });
    println!("COUNT {name}: {count:?}");
    assert_eq!(count.missed, 0, "{name}: {count:?}, {first:?}");
    assert!(count.found > jobs() / 10 && count.clear > jobs() / 10, "{name}: {count:?}");
}

#[test]
fn no_clamp_is_missed_beside_a_table_with_no_end() {
    judged("no end, one way", &b_table(None, Some(false)), 1);
}

#[test]
fn no_clamp_is_missed_beside_a_table_with_no_end_that_can_wrap() {
    judged("no end, can wrap", &b_table(None, None), 2);
}

#[test]
fn no_clamp_is_missed_beside_a_table_with_two_turns() {
    judged("B -360 to 360", &b_table(Some((-360.0, 360.0)), Some(false)), 3);
}

#[test]
fn no_clamp_is_missed_beside_a_table_with_two_turns_that_can_wrap() {
    judged("B -360 to 360, can wrap", &b_table(Some((-360.0, 360.0)), None), 4);
}

#[test]
fn no_clamp_is_missed_beside_a_table_with_a_short_travel() {
    judged("B -190 to 190", &b_table(Some((-190.0, 190.0)), Some(false)), 5);
}

#[test]
fn no_clamp_is_missed_beside_a_table_with_one_turn() {
    judged("B 0 to 360", &b_table(Some((0.0, 360.0)), Some(true)), 6);
}
