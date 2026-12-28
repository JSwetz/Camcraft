//! #9500: "Under stock in vise" fits parallels to the room between soft jaws,
//! drops the soft jaws with the vise in one undoable step, and refuses by name
//! when the room between the soft jaws is too narrow.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::commands::{AccessoryPlacement, InsertAccessory, InsertVise, VisePlacement};
use camcraft_app::geometry::{Point3, quat_rotate_point};
use camcraft_app::stock::StockShape;
use camcraft_app::vise;
use camcraft_app::world::new_world;

const SOFT_H: f64 = 25.0;
const SOFT_W: f64 = 100.0;
const THICK: f64 = 20.0;
const HALF: f64 = 22.0;

/// Place a stock box, a vise opened to `opening`, and the requested soft jaws
/// on the vise floor (`z = 0`), all turned by `turn` degrees round Z about
/// `mid`. Each soft jaw entry is `(side, thickness, reversed, sunk)` where
/// `side` is `+1.0` for the fixed-jaw side and `-1.0` for the moving-jaw side.
fn soft_job(
    size: &str,
    mid: (f64, f64),
    turn: f64,
    stock_dy: f64,
    opening: f64,
    jaws: &[(f64, f64, bool, f64)],
) -> (Job, Vec<String>) {
    let world = new_world();
    let mut h = History::default();
    let rad = turn.to_radians();
    let half = 0.5 * rad;
    let rot = [0.0, 0.0, half.sin(), half.cos()];
    let spot = |x: f64, y: f64, z: f64, extra_deg: f64| {
        let d = quat_rotate_point(rot, Point3::new(x, y, z));
        let a = 0.5 * (turn + extra_deg).to_radians();
        Location { pos: Point3::new(mid.0 + d.x, mid.1 + d.y, d.z), rot: [0.0, 0.0, a.sin(), a.cos()] }
    };
    let (dx, dy) = if (turn % 180.0).abs() < 1e-6 { (60.0, stock_dy) } else { (stock_dy, 60.0) };
    let stock_loc = Location { pos: Point3::new(mid.0, mid.1, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: TALL }, stock_loc).expect("stock"));

    let p = vise::size(size).expect(size).half_open().with_opening(opening);
    let vise_y = if size == FIXED { 0.5 * opening } else { 0.0 };
    let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(spot(0.0, vise_y, 0.0, 0.0))).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);

    let mut soft_names = Vec::new();
    for &(side, thick, reversed, sunk) in jaws {
        let soft = Accessory::SoftJaw { width: SOFT_W, height: SOFT_H, thickness: thick, spec: JawSpec::default() };
        let face = 0.5 * opening - thick + sunk;
        let base_deg = if side > 0.0 { 0.0 } else { 180.0 };
        let (y, deg) = if reversed { (face + thick, base_deg + 180.0) } else { (face, base_deg) };
        let cmd = InsertAccessory::new(&world, &soft, None, AccessoryPlacement::At(spot(0.0, side * y, 0.0, deg))).expect("soft jaw");
        soft_names.push(cmd.name().to_owned());
        h.execute(&world, cmd);
    }
    (Job { world, h, vise, top: TALL }, soft_names)
}

/// The exact #9500 job on both vise styles and all four quarter turns:
/// parallels fit inside the 44 mm room between the two 20 mm soft jaws, the
/// soft jaws drop with the vise, seat_check has no finding, and undo/redo
/// restores every fixture cleanly.
#[test]
fn the_pair_fits_between_the_soft_jaws_and_drops_them_with_the_vise() {
    let two = [(1.0, THICK, false, 0.0), (-1.0, THICK, false, 0.0)];
    for (size, turn) in [CENTRED, FIXED].into_iter().flat_map(|s| TURNS.map(|t| (s, t))) {
        for mid in [(0.0, 0.0), (30.0, -12.0)] {
            let case = format!("{size}, turned {turn}, mid {mid:?}");
            let (mut j, softs) = soft_job(size, mid, turn, 2.0 * HALF, 2.0 * (HALF + THICK), &two);
            let vise_before = j.pose(&j.vise);
            let softs_before: Vec<Location> = softs.iter().map(|n| j.pose(n)).collect();

            let pair = j.fitted(5.0);
            let def = fixture::def_of(&j.world, &model::find_by_name(&j.world, &pair).expect("pair")).expect("def");
            let Some(Accessory::Parallels { height, thickness, spacing, .. }) = def.accessory else {
                panic!("{case}: expected parallels accessory");
            };
            assert!((thickness - 5.0).abs() < 1e-6, "{case}: thickness {thickness}");
            assert!((spacing - 34.0).abs() < 1e-6, "{case}: expected spacing 34.0, got {spacing}");
            assert!((height - (SOFT_H + ABOVE - TALL)).abs() < 1e-6, "{case}: height {height}");

            let vise_after = j.pose(&j.vise);
            assert!((vise_after.pos.z + height).abs() < 1e-6, "{case}: vise z {}", vise_after.pos.z);
            for (name, before) in softs.iter().zip(&softs_before) {
                let after = j.pose(name);
                assert!((after.pos.z - vise_after.pos.z).abs() < 1e-6, "{case}: soft jaw '{name}' left vise floor: {after:?}");
                assert!((after.pos.x - before.pos.x).abs() < 1e-6 && (after.pos.y - before.pos.y).abs() < 1e-6, "{case}: '{name}' shifted in XY");
            }

            let found = seat_check::findings(&j.world);
            assert!(found.is_empty(), "{case}: seat_check findings: {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());

            assert!(j.through_hole(mid, 0.0).expect("clear of pair").contains("M30"), "{case}");

            // Fresh job: verify undo/redo restores vise and soft jaws, and a hole
            // into a bar is refused after redo.
            let (mut j2, softs2) = soft_job(size, mid, turn, 2.0 * HALF, 2.0 * (HALF + THICK), &two);
            let pair2 = j2.fitted(5.0);
            assert!(j2.h.undo(&j2.world), "{case}: undo");
            assert!(model::find_by_name(&j2.world, &pair2).is_none(), "{case}: pair still exists after undo");
            assert_eq!(j2.pose(&j2.vise), vise_before, "{case}: vise not restored on undo");
            for (name, before) in softs2.iter().zip(&softs_before) {
                assert_eq!(j2.pose(name), *before, "{case}: soft jaw '{name}' not restored on undo");
            }
            assert!(j2.h.redo(&j2.world), "{case}: redo");
            assert!(seat_check::findings(&j2.world).is_empty(), "{case}: findings after redo");
            for name in &softs2 {
                assert!((j2.pose(name).pos.z - j2.pose(&j2.vise).pos.z).abs() < 1e-6, "{case}: '{name}' z after redo");
            }
            let hit = j2.through_hole(mid, 15.5).expect_err("hole hits parallel bar");
            assert!(hit.contains("strikes a fixture") && hit.contains("Parallels"), "{case}: {hit}");
        }
    }
}

/// A single soft jaw on one side centres the parallels between that soft jaw
/// and the bare opposite vise jaw.
#[test]
fn a_single_soft_jaw_centres_the_pair_in_the_remaining_room() {
    for size in [CENTRED, FIXED] {
        for side in [1.0, -1.0] {
            let case = format!("{size}, single soft jaw side {side}");
            // Vise opened to 64 mm: 20 mm soft jaw on one side leaves 44 mm room.
            // Stock sits centred in that 44 mm room, shifted by -side * 10 mm.
            let opening = 2.0 * HALF + THICK;
            let world = new_world();
            let mut h = History::default();
            let shift = -side * 0.5 * THICK;
            let stock_loc = Location { pos: Point3::new(0.0, shift, 0.0), ..Default::default() };
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 2.0 * HALF, dz: TALL }, stock_loc).expect("stock"));
            let p = vise::size(size).expect(size).half_open().with_opening(opening);
            let vise_y = if size == FIXED { 0.5 * opening } else { 0.0 };
            let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(Location { pos: Point3::new(0.0, vise_y, 0.0), ..Default::default() })).expect("vise");
            let vise = cmd.name().to_owned();
            h.execute(&world, cmd);
            let soft = Accessory::SoftJaw { width: SOFT_W, height: SOFT_H, thickness: THICK, spec: JawSpec::default() };
            let face = 0.5 * opening - THICK;
            let deg: f64 = if side > 0.0 { 0.0 } else { 180.0 };
            let a = 0.5 * deg.to_radians();
            let at = Location { pos: Point3::new(0.0, side * face, 0.0), rot: [0.0, 0.0, a.sin(), a.cos()] };
            let scmd = InsertAccessory::new(&world, &soft, None, AccessoryPlacement::At(at)).expect("soft jaw");
            let sname = scmd.name().to_owned();
            h.execute(&world, scmd);

            let mut j = Job { world, h, vise, top: TALL };
            let pair = j.fitted(5.0);
            let def = fixture::def_of(&j.world, &model::find_by_name(&j.world, &pair).expect("pair")).expect("def");
            let Some(Accessory::Parallels { spacing, .. }) = def.accessory else { panic!("{case}") };
            assert!((spacing - 34.0).abs() < 1e-6, "{case}: spacing {spacing}");
            assert!((j.pose(&pair).pos.y - shift).abs() < 1e-6, "{case}: pair y {}", j.pose(&pair).pos.y);
            assert!((j.pose(&sname).pos.z - j.pose(&j.vise).pos.z).abs() < 1e-6, "{case}: soft jaw z");
            let found = seat_check::findings(&j.world);
            assert!(found.is_empty(), "{case}: findings: {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
        }
    }
}

/// When the room between soft jaws is too narrow for two parallels, the
/// command is refused and names the soft jaws.
#[test]
fn a_narrow_soft_jaw_gap_is_refused_by_name() {
    let two = [(1.0, THICK, false, 0.0), (-1.0, THICK, false, 0.0)];
    for size in [CENTRED, FIXED] {
        // 50 mm opening with two 20 mm soft jaws leaves 10 mm room.
        for (thick, fits) in [(4.0, true), (5.0, false), (6.0, false)] {
            let (j, softs) = soft_job(size, (0.0, 0.0), 0.0, 10.0, 50.0, &two);
            let res = j.pair(thick).err();
            assert_eq!(res.is_none(), fits, "{size}, thick {thick}: {res:?}");
            if let Some(why) = res {
                assert!(why.contains("soft jaw"), "{size}, thick {thick}: should name soft jaws: {why}");
                assert!(softs.iter().any(|n| why.contains(n)), "{size}, thick {thick}: should name {softs:?}: {why}");
            }
        }
        // Touching soft jaws (40 mm opening, two 20 mm soft jaws -> 0 mm room).
        let (j, softs) = soft_job(size, (0.0, 0.0), 0.0, 10.0, 40.0, &two);
        let why = j.pair(5.0).err().expect("zero room must be refused");
        assert!(why.contains("soft jaw") && softs.iter().any(|n| why.contains(n)), "{size}, zero room: {why}");
    }
}

/// Reversed or sunk plain soft jaws still yield the same safe fit with no
/// seat_check findings.
#[test]
fn reversed_or_sunk_soft_jaws_fit_cleanly() {
    for (label, jaws) in [
        ("reversed", [(1.0, THICK, true, 0.0), (-1.0, THICK, true, 0.0)]),
        ("sunk", [(1.0, THICK, false, 5.0), (-1.0, THICK, false, 5.0)]),
    ] {
        for size in [CENTRED, FIXED] {
            let (mut j, softs) = soft_job(size, (0.0, 0.0), 0.0, 2.0 * HALF, 2.0 * (HALF + THICK), &jaws);
            let pair = j.fitted(5.0);
            let def = fixture::def_of(&j.world, &model::find_by_name(&j.world, &pair).expect("pair")).expect("def");
            let Some(Accessory::Parallels { spacing, .. }) = def.accessory else { panic!("{size}, {label}") };
            assert!((spacing - 34.0).abs() < 1e-6, "{size}, {label}: spacing {spacing}");
            for name in &softs {
                assert!((j.pose(name).pos.z - j.pose(&j.vise).pos.z).abs() < 1e-6, "{size}, {label}: '{name}' z");
            }
            let found = seat_check::findings(&j.world);
            assert!(found.is_empty(), "{size}, {label}: {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
        }
    }
}
