//! Gate map (#6481): covers app::operation, app::mcp, app::project.
//! Provenance: original single-island reduction of #6481 and synthetic rest stock.

use super::*;
use camcraft_app::commands::{SetPostOptions, SetWcsOrigin};
use camcraft_app::geometry::{Point3, quat_from_euler};
use camcraft_app::mcp::Server;
use camcraft_app::schema::{Location, PostOptions};
use serde_json::{Value, json};

#[test]
fn adaptive_auto_on_an_island_cannot_silently_drop_air_only() {
    check_island("adaptive2_d");
}

#[test]
fn pocket_island_refuses_a_descent_in_stock() {
    check_island("pocket");
}

#[test]
fn pocket3d_island_refuses_a_descent_in_stock() {
    check_island("pocket3d");
}

fn check_island(kind: &str) {
    let mut server = Server::new();
    let mut id = 0;
    let mut call = |name: &str, arguments: Value, expect_error: bool| {
        id += 1;
        let msg = json!({"jsonrpc":"2.0", "id":id, "method":"tools/call",
            "params":{"name":name, "arguments":arguments}});
        let reply = server.handle(&msg).expect("reply");
        let result = &reply["result"];
        assert_eq!(result["isError"] == true, expect_error, "{name}: {reply}");
        result.clone()
    };
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/rest_adaptive_op/air_only.obj");
    call("import_model", json!({"path":path,"name":"part"}), false);
    call(
        "set_stock",
        json!({"box":{"dx":104.5,"dy":98,"dz":10}}),
        false,
    );
    call(
        "add_tool",
        json!({"catalog":"EM-0800-4FL","name":"D8"}),
        false,
    );
    call(
        "edit_tool",
        json!({"name":"D8","patch":{"center_cutting":kind!="adaptive2_d","flutes":3}}),
        false,
    );
    call(
        "add_operation",
        json!({"kind":kind,"name":"A","source":"part","tool":"D8",
        "params":{"bottom_z":{"reference":"top_of_model","offset":-3.5},"stepdown":10,"stock_to_leave":0.12}}),
        false,
    );
    call(
        "set_operation_area",
        json!({"operation":"A","area":{"containment":"outside","extension":1}}),
        false,
    );
    let original = (kind == "adaptive2_d").then(|| call("generate", json!({}), false));
    let edit = |on: bool| json!({"name":"A","params":{"links":{"approach":{"air_only":on}}}});
    call("edit_operation", edit(true), false);
    let job = call("get_job", json!({}), false);
    assert_eq!(
        job["structuredContent"]["operations"][0]["params"][kind]["links"]["approach"]["air_only"],
        true
    );
    let result = call("generate", json!({}), true);
    let text = result["content"][0]["text"].as_str().expect("diagnostic");
    assert!(
        text.to_lowercase().contains("air only")
            && ["X", "Y", "Z"].iter().all(|word| text.contains(word)),
        "{text}"
    );
    if let Some(original) = original {
        call("edit_operation", edit(false), false);
        assert_eq!(
            call("generate", json!({}), false)["structuredContent"],
            original["structuredContent"]
        );
    }
}

fn air_only(mut params: OpParams) -> OpParams {
    match &mut params {
        OpParams::Adaptive2D { links, .. } | OpParams::Pocket { links, .. } => {
            links.approach.air_only = true
        }
        _ => panic!("a clearing operation"),
    }
    params
}

#[test]
fn the_air_only_file_requires_a_reader_that_knows_the_policy() {
    use camcraft_app::project;
    let (w, mut h, _) = job(FLOOR);
    let initial = project::save_text(&w).unwrap();
    assert!(!initial.contains("air_only"));
    h.execute(
        &w,
        EditOperationParams::new(&w, "A2", air_only(adaptive(Some(from_ops())))).unwrap(),
    );
    let saved = project::save_text(&w).unwrap();
    let doc: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(doc["version"], project::AIR_ONLY_PROJECT_VERSION);
    let back = new_world();
    project::open(&back, &saved).unwrap();
    let entity = model::find_by_name(&back, "A2").unwrap();
    assert!(
        model::operation_of(&back, &entity)
            .unwrap()
            .params
            .links()
            .unwrap()
            .approach
            .air_only
    );
    let reason = camcraft_app::pattern_folder::member_problem(&back, "A2", &entity).unwrap();
    assert!(reason.contains("Air Only"), "{reason}");
    let reason = camcraft_app::commands::ChangeOperationKind::new(
        &back,
        "A2",
        operation::OpType::Face.ordinal(),
    )
    .err()
    .expect("Face would lose the policy");
    assert!(reason.to_string().contains("requires Air only"), "{reason}");
    assert!(h.undo(&w));
    assert_eq!(project::save_text(&w).unwrap(), initial);
}

/// Analytical replay, independent of production stock grids. Only credit the
/// D12 rougher's straight horizontal sweeps and the ends of its other cuts.
/// Each sample must have a cleared neighbourhood covering a whole grid cell.
fn cleared_by_rougher(rougher: &Toolpath, x: f64, y: f64, z: f64) -> bool {
    rougher.moves.iter().any(|m| {
        if m.kind == MoveKind::Rapid || m.to.z > z {
            return false;
        }
        let (dx, dy) = (m.from.x - m.to.x, m.from.y - m.to.y);
        let (u, v) = (x - m.to.x, y - m.to.y);
        let t = if m.from.z == m.to.z && m.arc.is_none() && dx * dx + dy * dy > 0.0 {
            ((u * dx + v * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (u - t * dx).hypot(v - t * dy) <= 6.0 - 0.036
    })
}

#[test]
fn earlier_sweeps_clear_the_entire_tool_at_each_depth_in_a_rotated_setup() {
    let (w, mut h, _) = job(FLOOR);
    h.execute(
        &w,
        SetWcsOrigin::new(
            &w,
            Location {
                pos: Point3::new(4.0, -2.0, 0.0),
                rot: quat_from_euler(0.0, 0.0, 90_f64.to_radians()),
            },
        )
        .unwrap(),
    );
    h.execute(
        &w,
        camcraft_app::commands::ChangeOperationKind::new(
            &w,
            "A2",
            operation::OpType::Pocket.ordinal(),
        )
        .unwrap(),
    );
    // Re-enter the centre of the area actually swept by R1. The second
    // cutter is small enough to leave the rim and the corners untouched.
    let mut second = rough(FLOOR);
    if let OpParams::Pocket {
        stock_to_leave,
        stepover,
        ..
    } = &mut second
    {
        *stock_to_leave = 5.0;
        *stepover = 2.0;
    }
    h.execute(
        &w,
        EditOperationParams::new(&w, "A2", air_only(second)).unwrap(),
    );
    let rougher = generate(&w, &mut h, "R1");
    let path = generate(&w, &mut h, "A2");
    // A cached strict path must be judged afresh against the loaded setup.
    let saved = camcraft_app::project::save_text(&w).unwrap();
    let back = new_world();
    camcraft_app::project::open(&back, &saved).unwrap();
    let op = model::find_by_name(&back, "A2").unwrap();
    assert!(model::operation_of(&back, &op).unwrap().stamp.is_none());

    // The proved path posts, but a controller blend would leave it.
    camcraft_app::posting::op_streams(&w).expect("the proved entry posts");
    let smooth = PostOptions {
        smoothing: true,
        ..PostOptions::default()
    };
    h.execute(&w, SetPostOptions::new(&w, smooth).unwrap());
    let why = camcraft_app::posting::op_streams(&w).unwrap_err();
    assert!(why.contains("turn off setup smoothing"), "{why}");

    let mut depths = Vec::new();
    for m in &path.moves {
        if m.to.z >= TOP || m.to.z >= m.from.z {
            continue;
        }
        assert!(
            m.arc.is_none() && m.to.x == m.from.x && m.to.y == m.from.y,
            "{m:?}"
        );
        depths.push(m.to.z);
        for i in -43..=43 {
            for j in -43..=43 {
                let (dx, dy) = (f64::from(i) * 0.05, f64::from(j) * 0.05);
                if dx.hypot(dy) <= 2.1 + 0.036 {
                    assert!(
                        cleared_by_rougher(&rougher, m.to.x + dx, m.to.y + dy, m.to.z),
                        "{m:?} uncleared at {dx}, {dy}"
                    );
                }
            }
        }
    }
    assert!(
        depths.contains(&18.0) && depths.contains(&FLOOR),
        "{depths:?}"
    );
}
