//! #9946: the steps for a reader without paths are the steps of the simulation, for each way that three setups can cut:
//! nothing, a Face, a Face in a folder whose copy 1 is off, a probe, and a torch.
//! Provenance: our own tests.

use super::*;
use crate::commands::{
    ActivateSetup, AddTool, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel, SetPatternInstanceEnabled, SetSetupMachine,
    SetStock,
};
use crate::geometry::{Point3, cube};
use crate::operation::{Height, OpParams, SrcRef, seed_params};
use crate::schema::{PatternKind, PatternOrder};
use crate::stock_sim::{carry::step_setups, plan_left_standing};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Nothing,
    Face,
    Beside,
    Probe,
    Torch,
}

fn seeded(is: impl Fn(&OpParams) -> bool) -> OpParams {
    (0..crate::operation::KIND_COUNT).map(seed_params).find(|p| is(p)).expect("a kind")
}

fn job(all: &[Does]) -> World {
    let w = crate::world::new_world();
    let mut h = History::default();
    let tool = |name: &str| crate::tools::catalog().into_iter().find(|(n, _)| *n == name).expect("a tool").1;
    for (name, tool) in [("T", tool("EM-0800-4FL")), ("P", tool("PRB-0400")), ("Torch", crate::tools::torch_tool(1.5))] {
        h.execute(&w, AddTool::new(&w, name, tool).expect("add"));
    }
    h.execute(&w, ImportModel::from_mesh("plate", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 5.0))));
    for (i, does) in all.iter().enumerate() {
        let setup = format!("Setup{}", i + 1);
        h.execute(&w, CreateSetup::new(&w, Some(&setup), None).expect("a setup"));
        h.execute(&w, ActivateSetup::new(&w, Some(&setup)).expect("activate"));
        h.execute(&w, SetStock::new(&w, crate::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 5.0 }, Default::default()).expect("a stock"));
        let (tool, src, params) = match does {
            Does::Nothing => continue,
            Does::Face | Does::Beside => ("T", SrcRef::Stock, seeded(|p| matches!(p, OpParams::Face { .. }))),
            Does::Probe => ("P", SrcRef::Stock, seeded(|p| matches!(p, OpParams::Probe { .. }))),
            Does::Torch => {
                h.execute(&w, SetSetupMachine::builtin(&w, &setup, "Tormach 1300PL").expect("a plasma table"));
                let mut p = seeded(|p| matches!(p, OpParams::PlasmaProfile(_)));
                if let OpParams::PlasmaProfile(o) = &mut p {
                    (o.clearance_z, o.top_z, o.bottom_z, o.lead_in, o.lead_out) = (Height::fixed(25.0), Height::fixed(5.0), Height::fixed(0.0), 2.0, 1.0);
                }
                ("Torch", SrcRef::Entity("plate".into()), p)
            }
        };
        let op = format!("Op{}", i + 1);
        h.execute(&w, CreateOperation::new(&w, &op, tool, src, params).expect("an operation"));
        if *does == Does::Beside {
            let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
            let folder = CreatePatternFolder::new(&w, &row, PatternOrder::ByTool, &[op]).expect("a folder");
            let key = folder.name().to_owned();
            h.execute(&w, folder);
            h.execute(&w, SetPatternInstanceEnabled::new(&w, &key, 1, false).expect("copy 1"));
        }
    }
    for (op, _) in crate::setup::operation_order(&w) {
        h.execute(&w, GenerateOperation::new(&w, &op).unwrap_or_else(|e| panic!("{all:?}: {op}: {e}")));
    }
    w
}

#[test]
fn the_steps_are_the_ones_of_the_simulation() {
    let does = [Does::Nothing, Does::Face, Does::Beside, Does::Probe, Does::Torch];
    let mut steps_seen = 0;
    for n in 0..does.len().pow(3) {
        let all = [does[n % 5], does[n / 5 % 5], does[n / 25]];
        if all == [Does::Nothing; 3] {
            continue; // no program
        }
        let w = job(&all);
        let sim = step_setups(&w, &plan_left_standing(&w).expect("a plan")).expect("the steps");
        let list = operations(&w);
        let ours: Vec<Option<String>> = setups(list.iter()).into_iter().map(|s| Some(s.to_owned())).collect();
        assert_eq!(ours, sim, "{all:?}");
        steps_seen += sim.len();
    }
    assert!(steps_seen > 124, "{steps_seen}");
}
