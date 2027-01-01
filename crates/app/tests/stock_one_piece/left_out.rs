//! #9946: jobs whose cuts the simulation leaves out, or that it does not follow: a torch, the mark of a center
//! punch, a folder whose copy 1 is off, and a setup on another machine between. Each row has the answer of `main`
//! as it was measured there, and the answer of this build. Beside them are jobs that `main` holds: each one stays held.
//! Provenance: our own tests.

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, LoadMachine, SetPostOptions, SetSetupMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{Height, KindInfo, OpParams, SrcRef, seed_params};
use camcraft_app::posting;
use camcraft_app::schema::{BetweenSetups, PostOptions};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{WorkMaterial, torch_tool};

use super::doc::*;

/// The holes of the plate: centre X and diameter. Each stands in its
/// own 40 x 40 mm cell, at Y 20.
const HOLES: [(f64, f64); 3] = [(20.0, 6.0), (60.0, 20.0), (100.0, 10.0)];
const SIDES: usize = 48;

/// A 120 x 40 x 5 mm plate with three round through holes (6, 20 and
/// 10 mm). Each cell is a ring of quads between the hole and the cell's
/// square, so the cells share their edge points.
pub fn plate() -> Mesh {
    let mut facets = Vec::new();
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    for (cx, d) in HOLES {
        let at = |k: usize, z: f64| -> (Point3, Point3) {
            let a = std::f64::consts::TAU * (k % SIDES) as f64 / SIDES as f64;
            let (c, s) = (a.cos(), a.sin());
            let reach = 20.0 / c.abs().max(s.abs());
            (Point3::new(cx - 60.0 + 0.5 * d * c, 0.5 * d * s, z), Point3::new(cx - 60.0 + reach * c, reach * s, z))
        };
        for k in 0..SIDES {
            let ((i0, o0), (i1, o1)) = (at(k, 5.0), at(k + 1, 5.0));
            facets.extend(quad(i0, o0, o1, i1));
            let ((j0, p0), (j1, p1)) = (at(k, 0.0), at(k + 1, 0.0));
            facets.extend(quad(j0, j1, p1, p0));
            // The hole's wall.
            facets.extend(quad(j0, i0, i1, j1));
        }
    }
    // The plate's four outer walls.
    let corner = |x: f64, y: f64, z: f64| Point3::new(x - 60.0, y - 20.0, z);
    for (a, b) in [((0.0, 0.0), (120.0, 0.0)), ((120.0, 0.0), (120.0, 40.0)), ((120.0, 40.0), (0.0, 40.0)), ((0.0, 40.0), (0.0, 0.0))] {
        facets.extend(quad(corner(a.0, a.1, 0.0), corner(b.0, b.1, 0.0), corner(b.0, b.1, 5.0), corner(a.0, a.1, 5.0)));
    }
    Mesh::from_facets(facets)
}

/// A document with a torch and the plate, and a sheet `dz` thick in each setup: its width and its material.
pub fn sheets(dz: f64, all: &[(f64, Option<WorkMaterial>)]) -> Doc {
    let mut d = Doc::new();
    d.h.execute(&d.w, AddTool::new(&d.w, "Torch", torch_tool(1.5)).expect("a torch"));
    d.h.execute(&d.w, ImportModel::from_mesh("plate", plate()));
    for (i, (dx, m)) in all.iter().enumerate() {
        d.setup(None);
        d.on(i + 1);
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: *dx, dy: 60.0, dz }, Default::default()).expect("a sheet"));
        d.material(i + 1, *m);
    }
    let options = PostOptions { between_setups: BetweenSetups::Continue, ..posting::post_options(&d.w) };
    d.h.execute(&d.w, SetPostOptions::new(&d.w, options).expect("run straight on"));
    d
}

/// The marks of the holes (`punch`), or the profile, in the setup.
pub fn torch(d: &mut Doc, setup: usize, punch: bool) {
    d.on(setup);
    let kind = |p: &OpParams| if punch { matches!(p, OpParams::CenterPunch(_)) } else { matches!(p, OpParams::PlasmaProfile(_)) };
    let mut p = (0..KindInfo::ALL.len()).map(seed_params).find(kind).expect("a kind");
    match &mut p {
        OpParams::CenterPunch(o) => (o.clearance_z, o.top_z, o.min_diameter, o.max_diameter) = (Height::fixed(25.0), Height::fixed(5.0), 3.0, 12.0),
        OpParams::PlasmaProfile(o) => (o.clearance_z, o.top_z, o.bottom_z, o.lead_in, o.lead_out) = (Height::fixed(25.0), Height::fixed(5.0), Height::fixed(0.0), 2.0, 1.0),
        _ => panic!("a kind"),
    }
    d.h.execute(&d.w, CreateOperation::new(&d.w, &format!("Op{setup}"), "Torch", SrcRef::Entity("plate".into()), p).expect("an operation"));
}

pub fn on_the_table(d: &mut Doc) {
    d.h.execute(&d.w, LoadMachine::builtin(&d.w, "Tormach 1300PL").expect("a plasma table"));
}

pub fn mounted(d: &mut Doc, setup: usize, machine: &str) {
    d.h.execute(&d.w, SetSetupMachine::builtin(&d.w, &name(setup), machine).expect("a machine"));
}

/// The files, one for each machine, or why there are none.
pub fn files(d: &Doc) -> Result<Vec<String>, String> {
    let dir = tempfile::tempdir().expect("a folder");
    Ok(posting::post_mounts(&d.generated().w, &dir.path().join("a.nc"))?.into_iter().map(|f| f.posted.program).collect())
}

/// What the app says: the number of files or "held", and the kinds of the gate and of the warnings in their order.
fn answer(d: &Doc) -> String {
    let made = d.generated();
    let report = posting::verification_report(&made.w);
    let mut kinds: Vec<String> = report.kind_names().into_iter().map(|k| k.unwrap_or("?").to_owned()).collect();
    kinds.extend(report.warnings.iter().map(|w| w.kind.to_string()).filter(|k| k.contains("one_piece")));
    kinds.dedup();
    let posts = files(d).map_or_else(|_| "held".to_owned(), |f| format!("{} files", f.len()));
    [vec![posts], kinds].concat().join(" ")
}

const TWO: &str = "held one_piece_two_materials";

/// A Face in each setup, the next one lower.
pub fn faced(mut d: Doc, setups: &[usize]) -> Doc {
    for (setup, z) in setups.iter().zip([19.0, 18.5, 18.0, 17.5]) {
        d.face_to(*setup, Some(z));
    }
    d
}

/// Marks in Setup1, an empty Setup2, a profile in Setup3, on a plasma table.
pub fn marked(m: Option<WorkMaterial>) -> Doc {
    let mut d = sheets(5.0, &[(140.0, STEEL), (140.0, m), (130.0, m)]);
    on_the_table(&mut d);
    torch(&mut d, 1, true);
    torch(&mut d, 3, false);
    d
}

/// A mill, a plasma table with its own sheet, and the first mill again.
pub fn table_between(first: Option<WorkMaterial>, second: Option<WorkMaterial>, third: Option<WorkMaterial>) -> Doc {
    let mut d = sheets(6.0, &[(140.0, first), (140.0, second), (140.0, third)]);
    d.own(2);
    mounted(&mut d, 2, "Tormach 1300PL");
    d.face_to(1, Some(5.7));
    torch(&mut d, 2, false);
    d.face_to(3, Some(5.3));
    d
}

/// The same with a second mill.
pub fn mill_between(m: Option<WorkMaterial>) -> Doc {
    let mut d = Doc::blocks(&[STEEL, m, m]);
    d.own(2);
    mounted(&mut d, 2, "Tormach 770M");
    faced(d, &[1, 2, 3])
}

/// The only cut of Setup2 is at the other copies of its folder.
pub fn beside(m: Option<WorkMaterial>) -> Doc {
    let mut d = Doc::blocks(&[STEEL, m, m]);
    d.own(2);
    let mut d = faced(d, &[1, 2, 3]);
    d.beside(2);
    d
}

/// A mill, then marks on the table in a sheet of `m`, and the profile there. The first and the last say steel.
pub fn marks_after_a_mill(m: Option<WorkMaterial>) -> Doc {
    let mut d = sheets(6.0, &[(140.0, STEEL), (140.0, m), (140.0, STEEL)]);
    for setup in [2, 3] {
        mounted(&mut d, setup, "Tormach 1300PL");
    }
    d.face_to(1, Some(5.7));
    torch(&mut d, 2, true);
    torch(&mut d, 3, false);
    d
}

/// Marks and a profile on the table, and a mill in Setup3.
pub fn mill_beside(m: Option<WorkMaterial>) -> Doc {
    let mut d = sheets(5.0, &[(140.0, STEEL), (130.0, m), (140.0, m)]);
    on_the_table(&mut d);
    torch(&mut d, 1, true);
    torch(&mut d, 2, false);
    d.on(3);
    d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: 140.0, dy: 60.0, dz: 6.0 }, Default::default()).expect("a block"));
    d.material(3, m);
    mounted(&mut d, 3, "Tormach 770M");
    d.own(3);
    d.face_to(3, Some(5.3));
    d
}

/// Two setups on a second mill, turned over and turned back, each with its own block, and the first mill again.
pub fn turned_between(m: Option<WorkMaterial>) -> Doc {
    let mut d = Doc::blocks(&[STEEL, m, m, m]);
    d.part();
    d.turned(2);
    for setup in [2, 3] {
        d.own(setup);
        mounted(&mut d, setup, "Tormach 770M");
    }
    faced(d, &[1, 2, 3, 4])
}

/// Setup1 is empty, the cut of Setup2 is at the other copies, and the one step of the program is on a second mill. The
/// simulation reads the block of Setup1 for Setup2.
pub fn first_block(m: Option<WorkMaterial>) -> Doc {
    let mut d = Doc::blocks(&[STEEL, m, m]);
    d.part();
    d.turned(3);
    d.own(3);
    mounted(&mut d, 3, "Tormach 770M");
    let mut d = faced(d, &[2, 3]);
    d.beside(2);
    d
}

/// The first mill cuts at the other copies only, a second mill has its own metal, and the first mill cuts after it.
pub fn beside_and_back(m: Option<WorkMaterial>) -> Doc {
    let mut d = Doc::blocks(&[STEEL, m, m]);
    d.own(2);
    mounted(&mut d, 2, "Tormach 770M");
    let mut d = faced(d, &[1, 2, 3]);
    d.beside(1);
    d
}

/// Another metal on a second mill, and an empty setup back on the first one after it: no cut meets two metals.
fn empty_at_the_end() -> Doc {
    let mut d = Doc::blocks(&[BRASS, BRASS, STEEL, BRASS]);
    d.part();
    d.takes(2);
    d.own(3);
    mounted(&mut d, 3, "Tormach 770M");
    d.turned(4);
    faced(d, &[1, 3])
}

/// Steel in each setup, the own stock of Setup2 picked, and `on` on another mill.
pub fn steel(setups: usize, on: Option<usize>) -> Doc {
    let mut d = Doc::blocks(&vec![STEEL; setups]);
    d.own(2);
    if let Some(on) = on {
        mounted(&mut d, on, "Tormach 770M");
    }
    d
}

pub fn probed(mut d: Doc, setup: usize) -> Doc {
    d.face_to(setup, Some(12.0));
    super::probe::managed(&mut d, setup);
    d
}

/// Name, job, the answer of `main` (measured), the answer now.
fn rows() -> Vec<(&'static str, Doc, &'static str, &'static str)> {
    let turned_takes = || {
        let mut d = Doc::blocks(&[STEEL, BRASS]);
        d.part();
        d.turned(2);
        d.takes(2);
        faced(d, &[1, 2])
    };
    let past = || {
        let mut d = Doc::blocks(&[STEEL, STEEL, BRASS]);
        d.own(2);
        faced(d, &[1, 3])
    };
    vec![
        // Two materials on one piece.
        ("marks, empty, profile", marked(BRASS), "1 files", TWO),
        ("mill, table, mill", table_between(STEEL, BRASS, BRASS), "2 files", TWO),
        ("mill, second mill, mill", mill_between(BRASS), "2 files", TWO),
        ("the only cut beside", beside(BRASS), "1 files", TWO),
        ("marks, profile, a mill", mill_beside(BRASS), "2 files", TWO),
        ("turned on a second mill", turned_between(BRASS), "2 files", TWO),
        ("an empty first setup", first_block(BRASS), "2 files", TWO),
        ("a cut beside, and back on the first mill", beside_and_back(BRASS), "2 files", TWO),
        ("marks and a profile after a mill", marks_after_a_mill(BRASS), "2 files", TWO),
        // The same with one material.
        ("marks, empty, profile, one material", marked(STEEL), "1 files", "1 files"),
        ("mill, table, mill, one material", table_between(STEEL, STEEL, STEEL), "2 files", "2 files"),
        ("mill, second mill, mill, one material", mill_between(STEEL), "2 files", "2 files"),
        ("the only cut beside, one material", beside(STEEL), "1 files", "1 files"),
        ("marks, profile, a mill, one material", mill_beside(STEEL), "2 files", "2 files"),
        ("turned on a second mill, one material", turned_between(STEEL), "2 files", "2 files"),
        ("an empty first setup, one material", first_block(STEEL), "2 files", "2 files"),
        ("a cut beside, and back, one material", beside_and_back(STEEL), "2 files", "2 files"),
        ("marks and a profile after a mill, one material", marks_after_a_mill(STEEL), "2 files", "2 files"),
        ("an empty setup at the end", empty_at_the_end(), "2 files", "2 files"),
        // Held on `main`.
        ("two cuts in one hold", faced(Doc::blocks(&[STEEL, BRASS]), &[1, 2]), TWO, TWO),
        ("past an empty own block", past(), TWO, TWO),
        ("turned, and taken over", turned_takes(), TWO, TWO),
        ("the torch cut the last metal", table_between(BRASS, STEEL, BRASS), TWO, TWO),
        ("a probe on a picked block", probed(faced(steel(2, None), &[1]), 2), "held probe_on_own_stock", "held probe_on_own_stock"),
        ("a probe back on the first mill", probed(faced(steel(4, Some(3)), &[1, 2, 3]), 4), "held probe_on_own_stock", "held probe_on_own_stock"),
        ("a probe on a second mill", probed(faced(steel(3, Some(3)), &[1]), 3), "held probe_on_own_stock", "held probe_on_own_stock"),
        ("a strap in a picked block", super::strap::strapped(faced_deep(steel(2, None)), 2), "held fixture_in_work", "held fixture_in_work"),
        ("a strap in a block of a second mill", super::strap::strapped(faced_deep(steel(2, Some(2))), 2), "held fixture_in_work", "held fixture_in_work"),
        // A warning.
        ("no word in Setup2", faced(Doc::blocks(&[STEEL, None]), &[1, 2]), "1 files one_piece_no_material", "1 files one_piece_no_material"),
    ]
}

/// Setup1 is cut to Z10.
fn faced_deep(mut d: Doc) -> Doc {
    d.face_to(1, Some(10.0));
    d
}

#[test]
fn each_job_has_its_answer_and_no_hold_of_main_ends() {
    let mut wrong = Vec::new();
    for (name, d, main, now) in rows() {
        let says = answer(&d);
        println!("ROW {name} | {main} | {says}");
        if says != now {
            wrong.push(format!("{name}: {says}, not {now}"));
        }
        assert!(!main.starts_with("held") || now == main, "{name}: a hold of main");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
