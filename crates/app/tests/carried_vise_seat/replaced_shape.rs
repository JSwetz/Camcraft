//! #9604: replacing a built-in vise, accessory or mod vise jaw with an imported
//! shape (`UpdateModel`) drops its parametric sizes in the same undo step, and
//! `seat_check` ignores stale sizes when the mesh does not match them.
//! Provenance: our own fixtures over the scenario of #9604.

use super::*;
use camcraft_app::commands::{SetAccessory, UpdateModel};

fn tiny_block() -> Mesh {
    cube(Point3::new(-5.0, -35.0, -60.0), Point3::new(5.0, -25.0, -50.0))
}

fn def_of(world: &World, name: &str) -> camcraft_app::schema::FixtureDef {
    fixture::def_of(world, &model::find_by_name(world, name).expect(name)).expect("fixture def")
}

#[test]
fn update_model_on_builtin_vise_drops_sizes_and_undo_restores_them() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = fit(&world, 0.0).expect("fits");
    let vise_name = cmd.name().to_owned();
    let orig_params = cmd.params().cloned().expect("vise params");
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
    assert!(seat_check::findings(&world).is_empty(), "fitted vise is clean: {:?}", seat_check::findings(&world));

    // Replace the built-in vise's mesh with a small block 50 mm under the stock.
    h.execute(&world, UpdateModel::new(&world, &vise_name, tiny_block()).expect("update"));
    assert!(def_of(&world, &vise_name).vise.is_none(), "UpdateModel must drop FixtureDef::vise");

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

    // Undo restores both the vise mesh and its built-in sizes.
    assert!(h.undo(&world));
    assert_eq!(def_of(&world, &vise_name).vise.as_ref(), Some(&orig_params));
    assert!(seat_check::findings(&world).is_empty(), "undo restores clean seat: {:?}", seat_check::findings(&world));

    // Redo drops them again.
    assert!(h.redo(&world));
    assert!(def_of(&world, &vise_name).vise.is_none());
    assert!(
        seat_check::findings(&world).iter().any(|f| f.fixture == vise_name && f.kind == "fixture_seat_not_checked"),
        "redo must drop vise sizes again"
    );
}

#[test]
fn update_model_on_builtin_parallels_drops_sizes_and_holds_floating_stock() {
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

    // Replace the 6 mm parallels with a 2 mm block: 4 mm of air under the stock.
    let low_block = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 2.0));
    h.execute(&world, UpdateModel::new(&world, &par_name, low_block).expect("update"));
    assert!(def_of(&world, &par_name).accessory.is_none(), "UpdateModel must drop FixtureDef::accessory");

    let findings = seat_check::findings(&world);
    assert!(
        findings.iter().any(|f| f.fixture == par_name && f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked"),
        "replaced parallels must be reported as an imported fixture: {findings:?}"
    );
    assert!(
        findings.iter().any(|f| f.fixture == vise_name && f.level == Level::Hold),
        "vise must no longer treat replaced parallels as 6 mm support: {findings:?}"
    );

    // Undo restores the parallels sizes and clean seat.
    assert!(h.undo(&world));
    assert_eq!(def_of(&world, &par_name).accessory.as_ref(), Some(&orig_acc));
    assert!(seat_check::findings(&world).is_empty(), "undo restores clean seat: {:?}", seat_check::findings(&world));
}

#[test]
fn update_model_on_builtin_block_and_chuck_drops_sizes_and_undo_restores() {
    // Built-in block under carried stock.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let blk = Accessory::Block { length: 76.2, width: 50.8, height: 25.4 };
    let cmd = InsertAccessory::new(&world, &blk, Some("Setup2"), AccessoryPlacement::At(at(0.0, 0.0, -25.4))).expect("block");
    let blk_name = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(seat_check::findings(&world).is_empty(), "seated on block: {:?}", seat_check::findings(&world));

    h.execute(&world, UpdateModel::new(&world, &blk_name, tiny_block()).expect("update"));
    assert!(def_of(&world, &blk_name).accessory.is_none());
    assert!(
        seat_check::findings(&world)
            .iter()
            .any(|f| f.fixture == blk_name && f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked"),
        "replaced block must be unchecked imported fixture: {:?}",
        seat_check::findings(&world)
    );
    assert!(h.undo(&world));
    assert_eq!(def_of(&world, &blk_name).accessory.as_ref(), Some(&blk));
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
    assert!(def_of(&world, &chuck_name).accessory.is_none());
    assert!(h.undo(&world));
    assert_eq!(def_of(&world, &chuck_name).accessory.as_ref(), Some(&fitted));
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
    assert!(
        findings.iter().any(|f| f.fixture == vise_name && f.level == Level::Hold),
        "vise must hold when legacy parallels mesh does not match its sizes: {findings:?}"
    );
}

#[test]
fn update_model_on_mod_vise_jaw_drops_mod_jaw_and_undo_restores() {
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
    assert!(def_of(&world, &jaw_name).mod_jaw.is_none(), "UpdateModel must drop FixtureDef::mod_jaw");
    assert!(h.undo(&world));
    assert_eq!(def_of(&world, &jaw_name).mod_jaw, Some(orig_jaw));
}

#[test]
fn saved_project_with_mismatched_mod_jaw_mesh_is_treated_as_imported() {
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

    let jaw_entity = model::find_by_name(&world, &jaw_name).expect("mod jaw");
    model::set_facets(&world, &jaw_entity, tiny_block().facets);
    let saved = project::save_text(&world).expect("save");
    let loaded = new_world();
    project::open(&loaded, &saved).expect("open");
    assert!(def_of(&loaded, &jaw_name).mod_jaw.is_some(), "legacy file still carries mod_jaw key");

    let findings = seat_check::findings(&loaded);
    assert!(
        findings.iter().any(|f| f.fixture == jaw_name && f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked"),
        "seat_check must treat mismatched mod_jaw as imported: {findings:?}"
    );
}
