//! #9604: `UpdateModel` keeps the built-in `vise`, `accessory` and `mod_jaw`
//! sizes on `FixtureDef`. `seat_check` judges with them as before, so no hold
//! is lost, and says each vise and accessory that has another solid now. The
//! same solid read in again changes nothing.
//! Provenance: our own fixtures over the scenario of #9604.

use super::*;
use camcraft_app::commands::{SetAccessory, UpdateModel};
use camcraft_app::vise_print;

fn tiny_block() -> Mesh {
    cube(Point3::new(-5.0, -35.0, -60.0), Point3::new(5.0, -25.0, -50.0))
}

fn def_of(world: &World, name: &str) -> camcraft_app::schema::FixtureDef {
    fixture::def_of(world, &model::find_by_name(world, name).expect(name)).expect("fixture def")
}

fn is_built_in(world: &World, name: &str) -> bool {
    vise_print::built_in(world, &model::find_by_name(world, name).expect(name))
}

#[test]
fn update_model_on_builtin_vise_treats_it_as_imported_and_undo_restores() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = fit(&world, 0.0).expect("fits");
    let vise_name = cmd.name().to_owned();
    let orig_params = cmd.params().cloned().expect("vise params");
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
    assert!(seat_check::findings(&world).is_empty(), "fitted vise is clean: {:?}", seat_check::findings(&world));

    // Replace the built-in vise's mesh with a small block 50 mm under the stock.
    h.execute(&world, UpdateModel::new(&world, &vise_name, tiny_block()).expect("update"));
    assert_eq!(def_of(&world, &vise_name).vise.as_ref(), Some(&orig_params), "Option 1 keeps FixtureDef::vise");
    assert!(!is_built_in(&world, &vise_name), "replaced vise must not be built_in");

    let findings = seat_check::findings(&world);
    assert!(
        findings.iter().any(|f| f.fixture == vise_name && f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked"),
        "replaced vise must be treated as an imported fixture: {findings:?}"
    );
    let report = posting::verification_report(&world);
    assert!(
        report.warnings.iter().any(|w| w.kind == "fixture_seat_not_checked" && w.message.contains(&vise_name)),
        "post must warn that the replaced vise seat is not checked: {:?}",
        report.warnings
    );

    // Undo restores both the vise mesh and clean seat.
    assert!(h.undo(&world));
    assert!(is_built_in(&world, &vise_name));
    assert!(seat_check::findings(&world).is_empty(), "undo restores clean seat: {:?}", seat_check::findings(&world));

    // Redo treats it as imported again.
    assert!(h.redo(&world));
    assert!(!is_built_in(&world, &vise_name));
    assert!(
        seat_check::findings(&world).iter().any(|f| f.fixture == vise_name && f.kind == "fixture_seat_not_checked"),
        "redo must treat replaced vise as imported again"
    );
}

#[test]
fn update_model_on_builtin_parallels_at_a_carried_stock_is_said() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = InsertVise::new(&world, &low_vise(25.0), Some("Setup2"), VisePlacement::FitStock).expect("vise");
    let vise_name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let par = Accessory::default_of("parallels").expect("parallels");
    let place = AccessoryPlacement::UnderStockInVise { vise: vise_name.clone(), above: 8.0 };
    let cmd = InsertAccessory::new(&world, &par, Some("Setup2"), place).expect("parallels");
    let par_name = cmd.name().to_owned();
    let orig_acc = cmd.params().cloned().expect("accessory");
    h.execute(&world, cmd);
    assert!(seat_check::findings(&world).is_empty(), "seated on parallels: {:?}", seat_check::findings(&world));

    // Replace the 6 mm parallels with a 2 mm block. The sizes make no hold; the
    // post says that nothing read the shape that is there.
    let low_block = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 2.0));
    h.execute(&world, UpdateModel::new(&world, &par_name, low_block).expect("update"));
    assert_eq!(def_of(&world, &par_name).accessory.as_ref(), Some(&orig_acc), "Option 1 keeps FixtureDef::accessory");
    assert!(!is_built_in(&world, &par_name));

    let findings = seat_check::findings(&world);
    assert!(
        findings.iter().any(|f| f.fixture == par_name && f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked"),
        "replaced parallels must be reported as an imported fixture: {findings:?}"
    );
    assert!(findings.iter().all(|f| f.level != Level::Hold), "no hold that the sizes do not make: {findings:?}");

    op(&world, &mut h, "Outline", part(), contour(27.0, 20.0));
    let report = posting::verification_report(&world);
    assert!(
        report.warnings.iter().any(|w| w.kind == "fixture_seat_not_checked" && w.message.contains(&par_name)),
        "post must warn on replaced parallels: {:?}",
        report.warnings
    );

    // Undo restores the clean seat (undo the op first, then the UpdateModel).
    assert!(h.undo(&world));
    assert!(h.undo(&world));
    assert!(h.undo(&world));
    assert!(is_built_in(&world, &par_name));
    assert!(seat_check::findings(&world).is_empty(), "undo restores clean seat: {:?}", seat_check::findings(&world));
}

#[test]
fn update_model_on_builtin_block_and_chuck_is_said_and_undo_restores() {
    // Built-in block under carried stock.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let blk = Accessory::Block { length: 76.2, width: 50.8, height: 25.4 };
    let cmd = InsertAccessory::new(&world, &blk, Some("Setup2"), AccessoryPlacement::At(at(0.0, 0.0, -25.4))).expect("block");
    let blk_name = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(seat_check::findings(&world).is_empty(), "seated on block: {:?}", seat_check::findings(&world));

    h.execute(&world, UpdateModel::new(&world, &blk_name, tiny_block()).expect("update"));
    assert_eq!(def_of(&world, &blk_name).accessory.as_ref(), Some(&blk), "Option 1 keeps FixtureDef::accessory");
    assert!(!is_built_in(&world, &blk_name));
    assert!(
        seat_check::findings(&world)
            .iter()
            .any(|f| f.fixture == blk_name && f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked"),
        "replaced block must be unchecked imported fixture: {:?}",
        seat_check::findings(&world)
    );
    assert!(h.undo(&world));
    assert!(is_built_in(&world, &blk_name));
    assert!(seat_check::findings(&world).is_empty());

    // Built-in chuck on round stock.
    let (world, mut h) = bare(None, None, StockShape::Cylinder { diameter: 60.0, height: 40.0 });
    activate(&world, &mut h, "Setup1");
    let chuck = Accessory::default_of("three_jaw_chuck").expect("chuck");
    let cmd = InsertAccessory::new(&world, &chuck, Some("Setup1"), AccessoryPlacement::OnStock).expect("chuck");
    let chuck_name = cmd.name().to_owned();
    let fitted = cmd.params().cloned().expect("fitted chuck");
    h.execute(&world, cmd);
    h.execute(&world, UpdateModel::new(&world, &chuck_name, tiny_block()).expect("update"));
    assert_eq!(def_of(&world, &chuck_name).accessory.as_ref(), Some(&fitted));
    assert!(!is_built_in(&world, &chuck_name));
    let said = seat_check::findings(&world);
    assert!(said.iter().any(|f| f.fixture == chuck_name && f.kind == "fixture_seat_not_checked"), "{said:?}");
    assert!(h.undo(&world));
    assert!(is_built_in(&world, &chuck_name));
}

#[test]
fn set_vise_and_set_accessory_keep_parametric_sizes() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = InsertVise::new(&world, &low_vise(25.0), Some("Setup2"), VisePlacement::FitStock).expect("vise");
    let vise_name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let par = Accessory::default_of("parallels").expect("parallels");
    let place = AccessoryPlacement::UnderStockInVise { vise: vise_name.clone(), above: 8.0 };
    let cmd = InsertAccessory::new(&world, &par, Some("Setup2"), place).expect("parallels");
    let par_name = cmd.name().to_owned();
    let orig_par = cmd.params().cloned().expect("parallels");
    h.execute(&world, cmd);

    let orig_open = opening(&world, &vise_name);
    h.execute(&world, SetVise::opening(&world, &vise_name, orig_open + 4.0).expect("set vise"));
    assert!(near(opening(&world, &vise_name), orig_open + 4.0));
    assert!(h.undo(&world));
    assert!(near(opening(&world, &vise_name), orig_open));

    let taller = Accessory::Parallels { height: 10.0, thickness: 3.175, length: 152.4, spacing: 40.0 };
    h.execute(&world, SetAccessory::new(&world, &par_name, taller.clone()).expect("set accessory"));
    assert_eq!(def_of(&world, &par_name).accessory.as_ref(), Some(&taller));
    assert!(h.undo(&world));
    assert_eq!(def_of(&world, &par_name).accessory.as_ref(), Some(&orig_par));
}

#[test]
fn saved_project_with_mismatched_vise_or_accessory_mesh_is_treated_as_imported() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = fit(&world, 0.0).expect("fits");
    let vise_name = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));

    // Simulate a legacy project saved before #9604: FixtureDef::vise is still set,
    // while the entity's facets were replaced with a tiny block.
    let entity = model::find_by_name(&world, &vise_name).expect("vise");
    model::set_facets(&world, &entity, tiny_block().facets);
    let saved = project::save_text(&world).expect("save");
    let loaded = new_world();
    project::open(&loaded, &saved).expect("open");
    assert!(def_of(&loaded, &vise_name).vise.is_some(), "legacy file still carries vise key");

    let findings = seat_check::findings(&loaded);
    assert!(
        findings.iter().any(|f| f.fixture == vise_name && f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked"),
        "seat_check must ignore stale vise sizes when mesh does not match: {findings:?}"
    );

    // Legacy project with stale parallels sizes over a shorter replaced block.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = InsertVise::new(&world, &low_vise(25.0), Some("Setup2"), VisePlacement::FitStock).expect("vise");
    let vise_name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let par = Accessory::default_of("parallels").expect("parallels");
    let place = AccessoryPlacement::UnderStockInVise { vise: vise_name.clone(), above: 8.0 };
    let cmd = InsertAccessory::new(&world, &par, Some("Setup2"), place).expect("parallels");
    let par_name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let par_entity = model::find_by_name(&world, &par_name).expect("parallels");
    let low_block = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 2.0));
    model::set_facets(&world, &par_entity, low_block.facets);
    let saved = project::save_text(&world).expect("save");
    let loaded = new_world();
    project::open(&loaded, &saved).expect("open");
    assert!(def_of(&loaded, &par_name).accessory.is_some(), "legacy file still carries accessory key");

    let findings = seat_check::findings(&loaded);
    assert!(
        findings.iter().any(|f| f.fixture == par_name && f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked"),
        "seat_check must treat mismatched parallels as imported: {findings:?}"
    );
}

#[test]
fn update_model_on_mod_vise_jaw_keeps_mod_jaw_and_undo_restores() {
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let inch = 25.4;
    let plate_params = plate::preset("12 x 12 in").expect("preset").params();
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let corner = at(-3.5 * inch, -26.86 - fixed.face_offset - 2.5 * inch, 0.0);
    let plate_cmd = InsertPlate::new(&world, &plate_params, Some("Setup2"), PlatePlacement::At(corner)).expect("plate");
    let plate_name = plate_cmd.name().to_owned();
    h.execute(&world, plate_cmd);
    let pair = PlaceModVisePair::new(&world, &plate_name, &fixed, &adj, "C3", 0.0).expect("mod vise pair");
    let jaw_name = pair.names().0.to_owned();
    h.execute(&world, pair);
    let orig_jaw = def_of(&world, &jaw_name).mod_jaw.expect("mod_jaw");

    h.execute(&world, UpdateModel::new(&world, &jaw_name, tiny_block()).expect("update"));
    assert_eq!(def_of(&world, &jaw_name).mod_jaw.as_ref(), Some(&orig_jaw), "Option 1 keeps FixtureDef::mod_jaw (#9983)");
    assert!(h.undo(&world));
    assert_eq!(def_of(&world, &jaw_name).mod_jaw, Some(orig_jaw));
}

#[test]
fn saved_project_with_mismatched_mod_jaw_mesh_is_unchecked_in_seat_check() {
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let inch = 25.4;
    let plate_params = plate::preset("12 x 12 in").expect("preset").params();
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let corner = at(-3.5 * inch, -26.86 - fixed.face_offset - 2.5 * inch, 0.0);
    let plate_cmd = InsertPlate::new(&world, &plate_params, Some("Setup2"), PlatePlacement::At(corner)).expect("plate");
    let plate_name = plate_cmd.name().to_owned();
    h.execute(&world, plate_cmd);
    let pair = PlaceModVisePair::new(&world, &plate_name, &fixed, &adj, "C3", 0.0).expect("mod vise pair");
    let jaw_name = pair.names().0.to_owned();
    h.execute(&world, pair);

    // Place a block inside the built-in mod jaw so the jaw check holds it before replacement.
    let jaw_entity = model::find_by_name(&world, &jaw_name).expect("jaw");
    let jb = model::entity_world_aabb(&world, &jaw_entity).expect("jaw box");
    let mid_x = 0.5 * (jb.min.x + jb.max.x);
    let mid_y = 0.5 * (jb.min.y + jb.max.y);
    let blk = Accessory::Block { length: 20.0, width: 20.0, height: 10.0 };
    let blk_cmd = InsertAccessory::new(&world, &blk, Some("Setup2"), AccessoryPlacement::At(at(mid_x, mid_y, jb.min.z))).expect("block");
    let blk_name = blk_cmd.name().to_owned();
    h.execute(&world, blk_cmd);
    assert!(
        seat_check::findings(&world).iter().any(|f| f.fixture == blk_name && f.level == Level::Hold && f.kind == "fixture_in_a_jaw"),
        "built-in mod jaw must hold overlapping block before replacement: {:?}",
        seat_check::findings(&world)
    );

    // Replace the mod jaw mesh with a box covering the same AABB, then save and reopen.
    let jaw_at = model::transform_of(&world, &jaw_entity).expect("jaw transform").pos;
    let replaced_mesh = cube(
        Point3::new(jb.min.x - jaw_at.x, jb.min.y - jaw_at.y, jb.min.z - jaw_at.z),
        Point3::new(jb.max.x - jaw_at.x, jb.max.y - jaw_at.y, jb.max.z - jaw_at.z),
    );
    model::set_facets(&world, &jaw_entity, replaced_mesh.facets);
    let saved = project::save_text(&world).expect("save");
    let loaded = new_world();
    project::open(&loaded, &saved).expect("open");
    assert!(def_of(&loaded, &jaw_name).mod_jaw.is_some(), "saved project keeps mod_jaw key");

    let findings = seat_check::findings(&loaded);
    assert!(
        findings.iter().any(|f| f.fixture == blk_name && f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked" && f.what.contains(&jaw_name)),
        "mismatched mod jaw mesh must be reported as unchecked imported shape: {findings:?}"
    );
    assert!(
        !findings.iter().any(|f| f.fixture == blk_name && f.level == Level::Hold && f.kind == "fixture_in_a_jaw"),
        "mismatched mod jaw mesh must not hold using stale built-in jaw sizes: {findings:?}"
    );
}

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
    assert!(!is_built_in(&world, &name), "not the very mesh: no step of CamCraft moves it");
    assert!(findings_of(&world).is_empty(), "{:?}", findings_of(&world));
}
