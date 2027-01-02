//! #9966, from the review of PR #9983, on the job of the file above: a stock that
//! cannot be read or that is not there, the depth as the distance to move, and a
//! shape that is imported over a jaw or a block.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::commands::{DeleteEntity, ImportModel, SeatFixture, SetStockSourceOnly, UpdateModel};
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::schema::STOCK_NAME;

fn solid(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    cuboid(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))
}

/// Two blanks in one stock model: which one is held is not known.
fn two_blanks(j: &mut Job) {
    let mut t = solid([-30.0, -30.0, 0.0], [-5.0, 30.0, TALL]);
    t.extend(solid([5.0, -30.0, 0.0], [30.0, 30.0, TALL]));
    j.h.execute(&j.world, ImportModel::from_mesh("blanks", Mesh::from_facets(t)));
    j.h.execute(&j.world, ImportModel::from_mesh("part", Mesh::from_facets(solid([6.0, -29.0, 1.0], [29.0, 29.0, 48.0]))));
    let cmd = SetStock::new(&j.world, StockShape::FromModel { source: "blanks".into() }, Location::default()).expect("stock");
    j.h.execute(&j.world, cmd);
    j.h.execute(&j.world, SetStockSourceOnly::new(&j.world, true).expect("raw stock"));
}

#[test]
fn a_stock_that_cannot_be_read_does_not_hide_the_block() {
    let mut j = plain();
    let (block, jaw) = (j.beside(-40.0), j.fixed.clone());
    two_blanks(&mut j);
    let all = seat_check::findings(&j.world);
    assert!(all.iter().any(|f| f.what.contains("cannot be judged") && f.what.contains("2 pieces")), "the row needs such a stock: {all:?}");
    j.held("two blanks", &block, &jaw, "10.000 mm");
    // The block clear of the jaws: the same stock posts.
    let mut j = plain();
    j.beside(-25.4);
    two_blanks(&mut j);
    assert!(j.holds().is_empty(), "{:?}", j.holds());
    let program = j.post("Face1", "EM-0600-4FL", face(TALL - 1.0));
    assert!(program.is_ok(), "{program:?}");
}

/// A seat that waits for a toolpath of the setup before does not hide the block.
#[test]
fn a_seat_that_waits_does_not_hide_the_block() {
    let mut j = job(false, true, pair());
    j.beside(-40.0);
    j.h.execute(&j.world, ActivateSetup::new(&j.world, Some("Setup1")).expect("Setup1"));
    let later = CreateOperation::new(&j.world, "Later", "EM-0600-4FL", SrcRef::Stock, face(TALL - 0.6)).expect("Later");
    j.h.execute(&j.world, later);
    let all = seat_check::findings(&j.world);
    assert!(all.iter().any(|f| f.kind == "fixture_seat_waits"), "the row needs a seat that waits: {all:?}");
    assert_eq!(j.holds().iter().filter(|f| f.kind == "fixture_in_a_jaw").count(), 1, "{all:?}");
}

/// A block under a stock of the setup, 0.5 mm too high, can be seated on it. In the two jaws it
/// can too: the seat is the first hold on it, and the hold of the jaws stays.
#[test]
fn a_block_in_the_jaws_can_still_be_seated_on_the_stock() {
    for (wide, in_jaws) in [(50.0, 0), (70.0, 2)] {
        let mut j = plain();
        let stock = StockShape::Box { dx: 60.0, dy: 60.0, dz: TALL };
        j.h.execute(&j.world, SetStock::new(&j.world, stock, Location { pos: Point3::new(0.0, 0.0, 7.5), ..Location::default() }).expect("stock"));
        let cmd = InsertAccessory::new(
            &j.world,
            &Accessory::Block { length: 40.0, width: wide, height: 8.0 },
            j.setup,
            AccessoryPlacement::At(Location::default()),
        )
        .expect("block");
        let name = cmd.name().to_owned();
        j.h.execute(&j.world, cmd);
        let all = j.holds();
        let on_it: Vec<&Finding> = all.iter().filter(|f| f.fixture == name).collect();
        assert_eq!(on_it.iter().filter(|f| f.kind == "fixture_in_a_jaw").count(), in_jaws, "{wide}: {all:?}");
        assert!(on_it.first().is_some_and(|f| f.seats()), "{wide}: the seat is the first: {all:?}");
        assert!(SeatFixture::new(&j.world, &name).is_ok(), "{wide}: {:?}", SeatFixture::new(&j.world, &name).err());
    }
}

#[test]
fn a_document_with_no_stock_reads_the_block() {
    let mut j = plain();
    let (block, jaw) = (j.beside(-40.0), j.fixed.clone());
    j.h.execute(&j.world, DeleteEntity::new(&j.world, STOCK_NAME).expect("no stock"));
    let holds = j.holds();
    assert!(holds.len() == 1 && holds[0].fixture == block, "{holds:?}");
    assert!(holds[0].what.contains(&jaw) && holds[0].what.contains("10.000 mm"), "{holds:?}");
    let mut j = plain();
    j.beside(-25.4);
    j.h.execute(&j.world, DeleteEntity::new(&j.world, STOCK_NAME).expect("no stock"));
    assert!(j.holds().is_empty(), "{:?}", j.holds());
}

/// The number of the text is the distance to move: after it the block is clear.
#[test]
fn the_depth_is_the_distance_to_move() {
    for (case, size, y, deep) in [
        // Flush behind the face: 12.7 in the insert, and 12.7 in the body.
        ("over the seam", [76.2, 25.4, 25.4], -55.4, 25.4),
        // Low steel does not go out through the plate.
        ("low", [76.2, 50.8, 5.0], -40.0, 10.0),
        // Half of its 0.03 is in the insert and half in the body.
        ("thin, on the seam", [76.2, 0.03, 25.4], BEHIND - 0.015, 12.715),
    ] {
        let mut j = plain();
        let at = j.spot(BESIDE, y + 0.5 * size[1], 0.0, 0.0);
        let (block, jaw) = (j.block(size, at), j.fixed.clone());
        j.held(case, &block, &jaw, &format!("{deep:.3} mm"));
        let mut j = plain();
        let at = j.spot(BESIDE, y + deep + 0.5 * size[1], 0.0, 0.0);
        j.block(size, at);
        j.posts(case);
    }
}

/// The fixed jaw with its insert cut away beside the block: it ends at X25, and
/// the block starts at X30. Its sizes know nothing of the cut.
#[test]
fn a_shape_imported_over_a_jaw_or_a_block_is_said_and_not_held() {
    let cut = |j: &mut Job| {
        let (p, name) = (pair().0, j.fixed.clone());
        let (x, face) = (p.centre_x(), p.face_y());
        let front = face - p.jaw_thickness;
        let half = 0.5 * p.body_width;
        let mut t = solid([x - half, front - p.body_length, 0.0], [x + half, front, p.body_height]);
        t.extend(solid([x - half, front, 0.0], [x + 25.0, face, p.jaw_height]));
        j.h.execute(&j.world, UpdateModel::new(&j.world, &name, Mesh::from_facets(t)).expect("jaw"));
        name
    };
    let small = |j: &mut Job, name: &str| {
        // 10 mm shorter at the jaw: it ends at the face.
        let t = solid([-38.1, -15.4, 0.0], [38.1, 25.4, 25.4]);
        j.h.execute(&j.world, UpdateModel::new(&j.world, name, Mesh::from_facets(t)).expect("block"));
    };
    // The box round the cut jaw still has the block in it.
    let mut j = plain();
    let block = j.beside(-40.0);
    let jaw = cut(&mut j);
    let all = seat_check::findings(&j.world);
    let said =
        |f: &Finding| f.fixture == block && f.level == Level::Unchecked && f.what.contains(&jaw) && f.what.contains("imported shape");
    assert!(all.len() == 1 && said(&all[0]), "{all:?}");
    let program = j.post("Face1", "EM-0600-4FL", face(TALL - 1.0));
    assert!(program.is_ok(), "{program:?}");
    // The box round the smaller block only touches the jaw.
    let mut j = plain();
    let block = j.beside(-40.0);
    small(&mut j, &block);
    // #9604: no hold, and the post says that nothing read the seat of the shape that is there.
    let all = seat_check::findings(&j.world);
    let new = |f: &Finding| f.fixture == block && f.level == Level::Unchecked && f.what.starts_with("a model was imported over it");
    assert!(all.len() == 1 && new(&all[0]), "a smaller block: {all:?}");
    let program = j.post("Face1", "EM-0600-4FL", face(TALL - 1.0));
    assert!(program.is_ok(), "a smaller block: {program:?}");
    // A jaw with its own shape beside one that is cut: the block in it is held.
    let mut j = plain();
    cut(&mut j);
    let (block, jaw) = (j.beside(-10.8), j.moving.clone());
    j.held("the other jaw", &block, &jaw, "10.000 mm");
}
