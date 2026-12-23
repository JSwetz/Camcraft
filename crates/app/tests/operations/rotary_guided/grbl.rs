//! #8076 slice 2: a generated Rotary Guided operation through the post gate and the Grbl 1.1 post, on
//! the template. The creases of a twisted bar turn A in each cut, which needs a longer A travel than
//! the template states; the straight edges of a plain bar turn it between the cuts only.
//! Provenance: our own fixture over our own commands, machine file and post.
//! Gate map: covers app::posting, post::post (grbl.cps).

use crate::common::twisted_bar::{self, guided, hand_change};
use camcraft_app::commands::{GenerateOperation, History, LoadMachine, SelectPost, SetSetupNoseToAxis};
use camcraft_app::schema::PostRef;

const FILE: &str = include_str!("../../../../../assets/machines/grbl-4axis.mch");

fn posted(phi: fn(f64) -> f64, travel: &str, tag: &str) -> Result<String, String> {
    let dir = std::env::temp_dir();
    let (mch, out) = (dir.join(format!("grbl_{tag}_{}.mch", std::process::id())), dir.join(format!("grbl_{tag}_{}.nc", std::process::id())));
    std::fs::write(&mch, FILE.replace(r#""min": -180.0, "max": 180.0"#, travel)).expect("write the machine");
    let world = twisted_bar::world(0, phi, guided(0.0, None), |w, h| h.execute(w, LoadMachine::from_file(w, &mch).expect("machine")));
    let mut h = History::default();
    twisted_bar::state_pivot(&world);
    h.execute(&world, SetSetupNoseToAxis::new(&world, "Setup1", Some(250.0)).expect("the setup's measurement"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Grbl 1.1".into())).expect("post"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let done = camcraft_app::posting::post_setup(&world, &out).map(|p| p.program);
    let _ = (std::fs::remove_file(&mch), std::fs::remove_file(&out));
    done
}

#[test]
fn a_generated_guided_operation_posts_its_turning_cuts_in_g93() {
    let nc = posted(hand_change, r#""min": -360.0, "max": 360.0"#, "g93").unwrap_or_else(|e| panic!("the guided program posts: {e}"));
    let (mut inverse, mut cuts, mut turns) = (false, 0, 0);
    for l in nc.lines().filter(|l| !l.starts_with('(')) {
        inverse = (inverse || l.starts_with("G93")) && l != "G94";
        if inverse {
            assert!(l.contains("G1 X") && l.contains(" A") && l.contains(" F"), "{l}");
            cuts += 1;
        } else if l.contains('A') {
            assert!(l.starts_with("G0 A"), "{l}");
            turns += 1;
        }
    }
    assert!(cuts > 100 && turns > 10, "{cuts} cuts, {turns} turns");
}

#[test]
fn a_generated_guided_operation_on_straight_edges_turns_a_between_its_cuts_only() {
    let nc = posted(|_| 0.0, r#""min": -180.0, "max": 180.0"#, "g94").unwrap_or_else(|e| panic!("the guided program posts: {e}"));
    let turns = nc.lines().filter(|l| l.starts_with("G0 A")).count();
    assert!(!nc.contains("G93") && nc.contains("G1 X") && turns > 10, "{turns} turns\n{nc}");
}
