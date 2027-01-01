//! #10155: the first rapid of a lathe's axial drill is one block,
//! `G00 X0. Z<R>`, from a place that the program does not state. Where
//! stock that is still there stands over R, at any radius, that line can go
//! through it: the post is refused by name, at generation and live. A
//! program that removes that stock first posts as before.

use super::first_traverse::select_post;
use super::*;
use camcraft_app::stock::StockShape;
use camcraft_app::verify::Warning;

const POSTS: [&str; 3] = ["Fanuc Lathe", "Haas Lathe", "Centroid CNC12 Lathe"];
const RAW: f64 = 22.0;

/// A cup, its own stock: skin r30, bore r20 from Z0 to a floor at Z-20
/// with the 4 mm drill's hole on to Z-30, end Z-40.
fn cup() -> Mesh {
    revolve(&[(0.0, -40.0), (30.0, -40.0), (30.0, 0.0), (20.0, 0.0), (20.0, -20.0), (BORE, -20.0), (BORE, -30.0), (0.0, -30.0)])
}

/// The bored bar r10 at its finished length (Z20) in `stock` from END.
fn bar_in(stock: StockShape) -> (World, History) {
    on("lathe", bored(), Some(stock))
}

/// A machine of `kind` with one model, "bar", in `stock` from END (`None`:
/// the model itself is the stock).
fn on(kind: &str, part: Mesh, stock: Option<StockShape>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "m.mch".into(), Some(machine(kind))).expect("machine"));
    select_post(&world, &mut h, POSTS[0]);
    for t in ["DR-0400", "TN-1600-0R8"] {
        add_tool(&world, &mut h, t);
    }
    h.execute(&world, ImportModel::from_mesh("bar", part));
    let (shape, z) = stock.map_or((StockShape::FromModel { source: "bar".into() }, 0.0), |s| (s, END));
    set_stock(&world, &mut h, shape, z);
    (world, h)
}

fn set_stock(world: &World, h: &mut History, shape: StockShape, z: f64) {
    let at = Location { pos: Point3::new(0.0, 0.0, z), ..Default::default() };
    h.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

fn drill(entry: f64, floor: f64, r: f64, clearance: f64) -> OpParams {
    let mut p = axial_params(vec![Hole { entry_z: entry, floor_z: floor, ..hole(0.0, 0.0, BORE) }], None);
    if let OpParams::Drill { clearance_z, top_z, .. } = &mut p {
        *clearance_z = Height::fixed(clearance);
        // A lathe's axial drill has its R plane at the Top of Part Z.
        *top_z = Height::fixed(r);
    }
    p
}

/// The bar's drill with R 1 mm over its finished end.
fn bar_drill() -> OpParams {
    drill(TOP, FLOOR, TOP + 1.0, 30.0)
}

fn face_first(world: &World, h: &mut History) {
    let facing = OpParams::Facing {
        tolerance: 0.05,
        clearance_z: Height::fixed(30.0),
        top_z: Height::fixed(RAW),
        bottom_z: Height::fixed(TOP),
        stepdown: 0.5,
        feed: 150.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    };
    h.execute(world, CreateOperation::new(world, "Face", "TN-1600-0R8", SrcRef::Entity("bar".into()), facing).expect("facing"));
    h.execute(world, GenerateOperation::new(world, "Face").expect("the facing generates"));
}

/// The stock finding of a drill: its R plane and the top that stands.
fn stock_low(world: &World, name: &str) -> Option<(f64, f64)> {
    cache(world, name).expect("cached").warnings.iter().find_map(|w| match *w {
        Warning::FirstTraverseLow { at: 0, height_mm, top_mm, fixture: false, tilted: false, lathe: true } => Some((height_mm, top_mm)),
        _ => None,
    })
}

fn post(world: &World, tag: &str) -> Result<String, String> {
    let nc = tmp_nc(&format!("10155-{}", tag.replace(' ', "_")));
    let r = posting::post_setup(world, &nc).map(|p| p.program);
    let _ = std::fs::remove_file(&nc);
    r
}

#[test]
fn a_cup_with_r_under_its_rim_is_refused_on_each_lathe_post() {
    let (world, mut h) = on("lathe", cup(), None);
    create(&world, &mut h, "AX1", drill(-20.0, -30.0, -18.0, 10.0));
    let (r, top) = stock_low(&world, "AX1").unwrap_or_else(|| panic!("no finding for the rim over R: {:?}", cache(&world, "AX1").map(|c| c.warnings)));
    assert!((r + 18.0).abs() < 1e-6 && top.abs() < 1e-6, "R {r}, rim {top}");
    for name in POSTS {
        select_post(&world, &mut h, name);
        let why = post(&world, name).expect_err("the first rapid goes through the wall of the cup");
        for text in ["AX1", "Z-18.000", "stock top", "raise the R plane"] {
            assert!(why.contains(text), "{name}: no {text:?} in {why}");
        }
    }
}

#[test]
fn the_same_cup_with_r_over_its_rim_posts() {
    let (world, mut h) = on("lathe", cup(), None);
    create(&world, &mut h, "AX1", drill(-20.0, -30.0, 2.0, 10.0));
    assert_eq!(stock_low(&world, "AX1"), None);
    for name in POSTS {
        select_post(&world, &mut h, name);
        let text = post(&world, name).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(text.contains("Z2"), "{name}: {text}");
    }
}

/// R stands 1 mm over the faced end and 1 mm under the raw one, in a round
/// bar and in a box, whose corners the Facing must reach.
#[test]
fn a_bar_that_a_facing_makes_shorter_first_posts() {
    for (tag, stock) in [
        ("round", StockShape::Cylinder { diameter: 24.0, height: RAW - END }),
        ("box", StockShape::Box { dx: 24.0, dy: 24.0, dz: RAW - END }),
    ] {
        let (world, mut h) = bar_in(stock);
        face_first(&world, &mut h);
        create(&world, &mut h, "AX1", bar_drill());
        assert_eq!(stock_low(&world, "AX1"), None, "{tag}: the Facing removed the end over R");
        for name in POSTS {
            select_post(&world, &mut h, name);
            post(&world, name).unwrap_or_else(|e| panic!("{tag} {name}: {e}"));
        }
    }
}

#[test]
fn a_bar_with_no_facing_before_the_drill_is_refused() {
    let (world, mut h) = bar_in(StockShape::Cylinder { diameter: 24.0, height: RAW - END });
    let create = CreateOperation::new(&world, "AX1", "DR-0400", SrcRef::Entity("bar".into()), bar_drill());
    h.execute(&world, create.expect("create"));
    let refused = match GenerateOperation::new(&world, "AX1") {
        Err(_) => true,
        Ok(g) => {
            h.execute(&world, g);
            stock_low(&world, "AX1").is_some()
        }
    };
    assert!(refused, "R under the raw end has no refusal");
    assert!(post(&world, "raw").is_err());
}

/// The stock is highest away from the axis: a read under the drill does
/// not see the collar.
#[test]
fn a_stock_collar_over_r_is_refused_though_the_face_at_the_axis_is_under_it() {
    let (world, mut h) = on("lathe", bored(), None);
    let raw = revolve(&[(0.0, END), (15.0, END), (15.0, 25.0), (12.0, 25.0), (12.0, TOP), (0.0, TOP)]);
    h.execute(&world, ImportModel::from_mesh("raw", raw));
    set_stock(&world, &mut h, StockShape::FromModel { source: "raw".into() }, 0.0);
    h.execute(&world, camcraft_app::commands::SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    create(&world, &mut h, "AX1", bar_drill());
    let (r, top) = stock_low(&world, "AX1").expect("the collar stands over R");
    assert!((r - 21.0).abs() < 1e-6 && (top - 25.0).abs() < 1e-6, "R {r}, collar {top}");
    let why = post(&world, "collar").expect_err("the collar holds the post");
    assert!(why.contains("AX1") && why.contains("Z25.000"), "{why}");
}

/// One finish ride comes in from the front along the finished skin and takes
/// a collar of 5 mm off with its cutting edge. The drill then posts.
#[test]
fn a_collar_that_one_finish_ride_takes_off_first_does_not_hold_the_drill() {
    let (world, mut h) = on("lathe", bored(), None);
    let raw = revolve(&[(0.0, END), (15.0, END), (15.0, 25.0), (12.0, 25.0), (12.0, TOP), (0.0, TOP)]);
    h.execute(&world, ImportModel::from_mesh("raw", raw));
    set_stock(&world, &mut h, StockShape::FromModel { source: "raw".into() }, 0.0);
    h.execute(&world, camcraft_app::commands::SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    let finish = OpParams::ProfileFinish {
        tolerance: 0.05,
        clearance_z: Height::fixed(30.0),
        top_z: Height::fixed(25.0),
        bottom_z: Height::fixed(-10.0),
        feed: 120.0,
        plunge_feed: 60.0,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Finish", "TN-1600-0R8", SrcRef::Entity("bar".into()), finish).expect("finish"));
    h.execute(&world, GenerateOperation::new(&world, "Finish").expect("the finish generates"));
    create(&world, &mut h, "AX1", bar_drill());
    assert_eq!(stock_low(&world, "AX1"), None, "the finish ride took the collar");
    post(&world, "finished").unwrap_or_else(|e| panic!("the drill after the finish ride posts: {e}"));
}

/// A mill-turn writes its on-centre drill through a turning post: the same
/// block and the same answers.
#[test]
fn a_mill_turn_with_a_turning_post_answers_as_the_lathe() {
    for (r, held) in [(-18.0, true), (2.0, false)] {
        let (world, mut h) = on("mill-turn", cup(), None);
        create(&world, &mut h, "AX1", drill(-20.0, -30.0, r, 10.0));
        assert_eq!(stock_low(&world, "AX1").is_some(), held, "R {r}");
        match post(&world, "mill-turn") {
            Err(why) => assert!(held && why.contains("AX1") && why.contains("raise the R plane"), "R {r}: {why}"),
            Ok(text) => assert!(!held, "R {r} posts:\n{text}"),
        }
    }
}

/// The stock gets taller after the drill is generated: the live read has
/// the stock of now, not the verdict of the cache.
#[test]
fn a_stock_that_gets_taller_after_the_generate_holds_the_post() {
    let (world, mut h) = bar_in(StockShape::Cylinder { diameter: 24.0, height: TOP - END });
    create(&world, &mut h, "AX1", bar_drill());
    post(&world, "short").unwrap_or_else(|e| panic!("R over the bar posts: {e}"));
    set_stock(&world, &mut h, StockShape::Cylinder { diameter: 24.0, height: 5.0 + TOP - END }, END);
    let e = model::find_by_name(&world, "AX1").expect("op");
    let live = operation::first_traverse_entity_warnings(&world, &e);
    assert!(
        live.iter().any(|w| matches!(*w, Warning::FirstTraverseLow { fixture: false, lathe: true, top_mm, .. } if (top_mm - 25.0).abs() < 1e-6)),
        "the live read does not see the taller stock: {live:?}"
    );
    assert!(post(&world, "tall").is_err());
}
