//! #9604: an import over a built-in vise or parallels at a stock of the setup
//! itself, and what stays held. Provenance: our own fixtures.

use super::replaced_shape::{is_built_in, tiny_block};
use super::*;
use camcraft_app::commands::UpdateModel;

/// The setup with a stock of its own, 100 x 60 x 30, and a 125 mm vise that "Fit to the stock" placed, then
/// moved by `by`.
fn own_stock_in_a_vise(by: (f64, f64)) -> (World, History, String) {
    let (world, mut h) = bare(None, None, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 });
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    let p = camcraft_app::vise::size("125 mm").expect("125 mm").half_open();
    let cmd = InsertVise::new(&world, &p, Some("Setup1"), VisePlacement::FitStock).expect("fits");
    let (vise, mut to) = (cmd.name().to_owned(), cmd.location());
    h.execute(&world, cmd);
    (to.pos.y, to.pos.z) = (to.pos.y + by.0, to.pos.z + by.1);
    h.execute(&world, camcraft_app::commands::MoveFixture::new(&world, &vise, to).expect("moves"));
    (world, h, vise)
}

/// The job of #9604, at a stock of the setup itself: the sizes of the vise find nothing, and the post says
/// that nothing read the shape that is there.
#[test]
fn an_import_over_a_vise_at_an_own_stock_is_said() {
    let (world, mut h, vise) = own_stock_in_a_vise((0.0, 0.0));
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    h.execute(&world, UpdateModel::new(&world, &vise, tiny_block()).expect("update"));
    let found = seat_check::findings(&world);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].fixture == vise && found[0].level == Level::Unchecked && found[0].kind == "fixture_seat_not_checked", "{found:?}");
    let report = posting::verification_report(&world);
    assert!(report.warnings.iter().any(|w| w.kind == "fixture_seat_not_checked" && w.message.contains(&vise)), "{:?}", report.warnings);
    assert!(h.undo(&world));
    assert!(seat_check::findings(&world).is_empty(), "one undo: {:?}", seat_check::findings(&world));
}

/// A hold of `main` stays (#10164): an import over a vise that stands off an own stock does not let the job go.
#[test]
fn an_import_over_a_vise_off_an_own_stock_keeps_the_hold() {
    for by in [(0.0, -2.0), (0.0, -30.0), (-6.0, 0.0)] {
        let (world, mut h, vise) = own_stock_in_a_vise(by);
        let holds = || seat_check::findings(&world).into_iter().filter(|f| f.level == Level::Hold).map(|f| f.what).collect::<Vec<_>>();
        let before = holds();
        assert_eq!(before.len(), 1, "{by:?}: {before:?}");
        h.execute(&world, UpdateModel::new(&world, &vise, tiny_block()).expect("update"));
        assert_eq!(holds(), before, "{by:?}");
        // One line for the vise: its hold, and no second word of the import.
        let found = seat_check::findings(&world);
        assert!(!found.iter().any(|f| f.what.starts_with("a model was imported over it")), "{by:?}: {found:?}");
    }
}

/// Parallels under the part in the vise, and an import over them that is half as high: the sizes still carry
/// the part, and the post says that nothing read the shape that is there.
#[test]
fn an_import_over_parallels_in_a_vise_at_an_own_stock_is_said() {
    let (world, mut h, vise) = own_stock_in_a_vise((0.0, 0.0));
    let floor = -camcraft_app::vise::size("125 mm").expect("125 mm").half_open().seat_height();
    let pair = Accessory::Parallels { height: 10.0, thickness: 4.0, length: 80.0, spacing: 30.0 };
    let spot = model::transform_of(&world, &model::find_by_name(&world, &vise).expect("vise")).expect("place");
    let on_the_floor = Location { pos: Point3::new(spot.pos.x, 0.0, spot.pos.z + floor), ..spot };
    let cmd = InsertAccessory::new(&world, &pair, Some("Setup1"), AccessoryPlacement::At(on_the_floor)).expect("pair");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    h.execute(&world, SeatFixture::new(&world, &vise).expect("its seat"));
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    let low = cube(Point3::new(-40.0, -17.0, 0.0), Point3::new(40.0, 17.0, 5.0));
    h.execute(&world, UpdateModel::new(&world, &name, low).expect("update"));
    let said: Vec<_> = seat_check::findings(&world).into_iter().map(|f| (f.fixture, f.level, f.kind)).collect();
    assert_eq!(said, [(name, Level::Unchecked, "fixture_seat_not_checked")]);
}

/// Import over fixture `name` its own solid as a file of 32 bit numbers gives it back, the facets turned
/// round in the list.
fn import_the_same_solid(world: &World, h: &mut History, name: &str) {
    let round = |p: Point3| Point3::new(f64::from(p.x as f32), f64::from(p.y as f32), f64::from(p.z as f32));
    let facets = model::facets_of(world, &model::find_by_name(world, name).expect(name)).expect("mesh");
    let mut mesh = tiny_block();
    mesh.facets = facets.iter().rev().map(|t| camcraft_app::geometry::Triangle { a: round(t.b), b: round(t.c), c: round(t.a) }).collect();
    h.execute(world, UpdateModel::new(world, name, mesh).expect("update"));
}

fn findings_of(world: &World) -> Vec<(String, Level, String)> {
    seat_check::findings(world).into_iter().map(|f| (f.fixture, f.level, f.what)).collect()
}

/// Review 8304748213, B1: at a carried stock a vise off its seat is held. The hold stays after an import,
/// of the same solid and of another one.
#[test]
fn an_import_over_a_vise_off_a_carried_stock_keeps_the_hold() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = fit(&world, 0.0).expect("fits");
    let (vise, mut to) = (cmd.name().to_owned(), cmd.location());
    h.execute(&world, cmd);
    (to.pos.y, to.pos.z) = (to.pos.y + 6.0, to.pos.z - 4.0);
    h.execute(&world, camcraft_app::commands::MoveFixture::new(&world, &vise, to).expect("moves"));
    let holds = || findings_of(&world).into_iter().filter(|f| f.1 == Level::Hold).collect::<Vec<_>>();
    let before = findings_of(&world);
    let held = holds();
    assert!(!held.is_empty(), "{before:?}");
    import_the_same_solid(&world, &mut h, &vise);
    assert_eq!(findings_of(&world), before, "the same solid changes nothing");
    h.execute(&world, UpdateModel::new(&world, &vise, tiny_block()).expect("update"));
    assert_eq!(holds(), held);
}

/// Review 8304748213, B2: the same parallels read in again do not hold a job that was clean.
#[test]
fn the_same_parallels_read_in_again_change_nothing() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = InsertVise::new(&world, &low_vise(25.0), Some("Setup2"), VisePlacement::FitStock).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let par = Accessory::default_of("parallels").expect("parallels");
    let place = AccessoryPlacement::UnderStockInVise { vise: vise.clone(), above: 8.0 };
    let cmd = InsertAccessory::new(&world, &par, Some("Setup2"), place).expect("parallels");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(findings_of(&world).is_empty(), "{:?}", findings_of(&world));
    import_the_same_solid(&world, &mut h, &name);
    assert!(!is_built_in(&world, &name), "the premise: not the very mesh");
    assert!(findings_of(&world).is_empty(), "{:?}", findings_of(&world));
}

/// A seat move refuses by name when the steel between the jaws has another solid: it would stay behind or
/// move by sizes that say nothing of it.
#[test]
fn a_seat_move_refuses_an_import_between_the_jaws() {
    let (world, mut h, vise) = own_stock_in_a_vise((0.0, -30.0));
    let floor = -camcraft_app::vise::size("125 mm").expect("125 mm").half_open().seat_height();
    let pair = Accessory::Parallels { height: 10.0, thickness: 4.0, length: 80.0, spacing: 30.0 };
    let spot = model::transform_of(&world, &model::find_by_name(&world, &vise).expect("vise")).expect("place");
    let on_the_floor = Location { pos: Point3::new(spot.pos.x, spot.pos.y, spot.pos.z + floor), ..spot };
    let cmd = InsertAccessory::new(&world, &pair, Some("Setup1"), AccessoryPlacement::At(on_the_floor)).expect("pair");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(SeatFixture::new(&world, &vise).is_ok(), "the premise: a hold that a move mends");
    let low = cube(Point3::new(-40.0, -17.0, 0.0), Point3::new(40.0, 17.0, 5.0));
    h.execute(&world, UpdateModel::new(&world, &name, low).expect("update"));
    let why = SeatFixture::new(&world, &vise).err().expect("refused").to_string();
    assert!(why.contains(&name) && why.contains("has an imported shape"), "{why}");
}
