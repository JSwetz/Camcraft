//! #9946: chains of three and four setups on up to three machines: each setup with a cut, a cut at the other copies of
//! a folder only, a torch, marks, a probe or nothing; its own stock or the one of before, picked or not, turned or not;
//! steel or brass.
//!
//! What is wrong comes from the simulation: `setup_stock::incoming` gives the body that the cut goes through, and its
//! width says whose block it is. The program of one machine is the same job without the setups of the other ones, so
//! that job is asked too. A cut is wrong where the material of that block is another one than the material of the
//! setup, which gives the feeds. No rule of the check is in it, no job is left out, and a job that is not posted is
//! counted by its reason. The same file runs on `main`, and the lines `CHAIN` are compared.
//! Provenance: our own tests.

use std::collections::BTreeMap;
use std::sync::Mutex;

use camcraft_app::commands::{AddTool, AlignPartToSetup, DeleteEntity, DeleteSetup, EditOperationParams, ImportModel, SetPostOptions, SetSetupStockSource, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::schema::{BetweenSetups, PostOptions};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::torch_tool;
use camcraft_app::{model, posting};

use super::doc::*;
use super::left_out::{mounted, plate, torch};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Nothing,
    Cuts,
    Beside,
    Probes,
    Marks,
    Torch,
}

#[derive(Clone, Copy, Debug)]
struct Link {
    does: Does,
    /// The own stock (`true`) or what the setup before leaves behind, picked by hand.
    picked: Option<bool>,
    turned: bool,
    second: bool,
    steel: bool,
    /// Only in the second set ([`FORMS`]): a block of another height by hand, a turn round about Z, a third mill.
    stated: bool,
    about_z: bool,
    third: bool,
    /// Only in the third set ([`MORE`]): the stock states no material, or it is the one of the setup before.
    silent: bool,
    shares: bool,
}

/// The step of the widths, mm: the program reads 0.001 mm as equal.
const WIDTH: f64 = 0.0002;
/// The underside of the plate, mm.
const LOW: f64 = 7.5;

/// From this number on the jobs have more forms: the first setup is empty in one of two, a block is stated with no pick,
/// a part is turned round about Z, and there is a third mill.
const FORMS: usize = 10_000;
/// From this one on there are up to five setups, stocks with no material, and one stock for two setups.
const MORE: usize = 20_000;

/// The job with the number `n`: the same one on each build.
fn chain(n: usize) -> Vec<Link> {
    let mut seed = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66;
    let mut pick = |of: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 20) % of
    };
    let does = [Does::Cuts, Does::Cuts, Does::Cuts, Does::Beside, Does::Torch, Does::Marks, Does::Probes, Does::Nothing];
    let forms = n >= FORMS;
    let mut link = |i: u64| Link {
        does: if forms && i == 0 && pick(2) == 0 { Does::Nothing } else { does[usize::try_from(pick(8)).expect("small")] },
        picked: [None, None, Some(true), Some(true), Some(false)][usize::try_from(pick(5)).expect("small")].filter(|_| i > 0),
        turned: i > 0 && pick(4) == 0,
        second: pick(3) == 0,
        steel: pick(2) == 0,
        stated: forms && i > 0 && pick(3) == 0,
        about_z: forms && i > 0 && pick(4) == 0,
        third: forms && pick(5) == 0,
        silent: n >= MORE && pick(8) == 0,
        shares: n >= MORE && i > 0 && pick(8) == 0,
    };
    let mut all: Vec<Link> = (0..3 + n as u64 % if n >= MORE { 3 } else { 2 }).map(&mut link).collect();
    // One stock has one material.
    for i in 1..all.len() {
        if all[i].shares {
            (all[i].steel, all[i].silent, all[i].stated) = (all[i - 1].steel, all[i - 1].silent, all[i - 1].stated);
        }
    }
    // A torch has the plate the right way up only, and a table of its own. A carry to another machine is refused and
    // such a job has no paths, so most changes of machine come with an own stock.
    let (mut over, mut before) = (false, None);
    for (i, s) in all.iter_mut().enumerate() {
        if matches!(s.does, Does::Torch | Does::Marks) {
            s.turned = over;
            s.picked = s.picked.filter(|own| *own);
        }
        let machine = Some(if matches!(s.does, Does::Torch | Does::Marks) { 2 } else if s.third { 3 } else { u8::from(s.second) });
        if i > 0 && machine != before && !(n + i).is_multiple_of(8) && (s.turned || s.picked == Some(false)) {
            s.picked = Some(true);
        }
        over ^= s.turned;
        before = machine;
    }
    all
}

/// The top of the body that lies in the setup.
fn top(d: &Doc, setup: usize) -> f64 {
    let made = d.generated_where_it_can();
    let own = || setup_stock::effective_stock_aabb(&d.w, Some(&name(setup))).map_or(20.0, |b| b.max.z);
    setup_stock::incoming(&made.w, &name(setup)).map_or_else(|_| own(), |b| b.max[2])
}

fn job(chain: &[Link]) -> Doc {
    let mut d = Doc::new();
    d.h.execute(&d.w, AddTool::new(&d.w, "Torch", torch_tool(1.5)).expect("a torch"));
    d.h.execute(&d.w, ImportModel::from_mesh("plate", lifted()));
    for (i, s) in chain.iter().enumerate() {
        d.setup(None);
        d.on(i + 1);
        let width = 140.0 + f64::from(u32::try_from(i).expect("a few")) * WIDTH;
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: width, dy: 60.0, dz: if s.stated { 22.0 } else { 20.0 } }, Default::default()).expect("a block"));
        d.material(i + 1, if s.silent { None } else if s.steel { STEEL } else { BRASS });
    }
    let options = PostOptions { between_setups: BetweenSetups::Continue, ..posting::post_options(&d.w) };
    d.h.execute(&d.w, SetPostOptions::new(&d.w, options).expect("run straight on"));
    let (mut over, mut round) = (false, false);
    for (i, s) in chain.iter().enumerate() {
        (over, round) = (over ^ s.turned, round ^ s.about_z);
        if over || round {
            let half = |is: bool| if is { 180.0 } else { 0.0 };
            d.h.execute(&d.w, AlignPartToSetup::angles(&d.w, &name(i + 1), [half(over), 0.0, half(round)]).expect("a turn"));
        }
    }
    for (i, s) in chain.iter().enumerate() {
        match s.picked {
            Some(true) => {
                if SetSetupStockSource::new(&d.w, &name(i + 1), StockSource::Own).is_err() {
                    d.takes(i + 1);
                }
                d.own(i + 1);
            }
            Some(false) => d.takes(i + 1),
            None => {}
        }
    }
    // A turn of a shared stock is refused, so the file gets it after the turns.
    if chain.iter().any(|s| s.shares) {
        let mut file: serde_json::Value = serde_json::from_str(&d.text()).expect("json");
        let all = file["entities"].as_array_mut().expect("entities");
        for i in (0..chain.len()).filter(|i| chain[*i].shares) {
            let stock = all.iter().find(|e| e["name"] == name(i)).expect("the setup before")["setup"]["stock"].clone();
            all.iter_mut().find(|e| e["name"] == name(i + 1)).expect("the setup")["setup"]["stock"] = stock;
        }
        d = Doc::open(&file.to_string());
    }
    // The machine comes after the pick: a pick of what another machine leaves behind is refused, a change is not.
    for (i, s) in chain.iter().enumerate() {
        match s.does {
            Does::Marks | Does::Torch => mounted(&mut d, i + 1, "Tormach 1300PL"),
            _ if s.third => mounted(&mut d, i + 1, "VMC 3-axis"),
            _ if s.second => mounted(&mut d, i + 1, "Tormach 770M"),
            _ => {}
        }
    }
    for (i, s) in chain.iter().enumerate() {
        match s.does {
            Does::Nothing => {}
            Does::Cuts | Does::Beside => {
                // Each cut is a little under the one before it, from the top of the body that lies there.
                let z = top(&d, i + 1) - 0.5;
                d.face_to(i + 1, Some(z));
                if s.does == Does::Beside {
                    d.beside(i + 1);
                }
            }
            Does::Marks => torch_at(&mut d, i + 1, true),
            Does::Torch => torch_at(&mut d, i + 1, false),
            Does::Probes => {
                let z = top(&d, i + 1);
                probe_at(&mut d, i + 1, z);
            }
        }
    }
    d
}

/// The plate in the middle of the block, so that there is metal over it and under it.
fn lifted() -> Mesh {
    let up = |p: Point3| Point3::new(p.x, p.y, p.z + LOW);
    Mesh::from_facets(plate().facets.iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))).collect())
}

/// Marks or the profile, at the heights of the lifted plate.
fn torch_at(d: &mut Doc, setup: usize, punch: bool) {
    torch(d, setup, punch);
    let op = format!("Op{setup}");
    let mut p = model::find_by_name(&d.w, &op).and_then(|e| model::operation_of(&d.w, &e)).expect("the torch").params;
    match &mut p {
        OpParams::CenterPunch(o) => o.top_z = Height::fixed(LOW + 5.0),
        OpParams::PlasmaProfile(o) => (o.top_z, o.bottom_z) = (Height::fixed(LOW + 5.0), Height::fixed(LOW)),
        _ => panic!("a torch"),
    }
    d.h.execute(&d.w, EditOperationParams::new(&d.w, &op, p).expect("the heights"));
}

/// A touch of the top of the body at `z`.
fn probe_at(d: &mut Doc, setup: usize, z: f64) {
    super::metal::probe(d, setup);
    let op = format!("Op{setup}");
    let mut p = model::find_by_name(&d.w, &op).and_then(|e| model::operation_of(&d.w, &e)).expect("the probe").params;
    let OpParams::Probe { target, clearance_z, .. } = &mut p else { panic!("a probe") };
    (*target, *clearance_z) = ([0.0, 0.0, z], Height::fixed(60.0));
    d.h.execute(&d.w, EditOperationParams::new(&d.w, &op, p).expect("the target"));
}

/// The setup whose block the body in `setup` is made of.
fn block_of(d: &Doc, setup: &str, setups: usize) -> Result<usize, String> {
    let b = setup_stock::incoming(&d.w, setup)?;
    let at = (b.max[0] - b.min[0] - 140.0) / WIDTH;
    (0..setups).find(|i| (at - f64::from(u32::try_from(*i).expect("a few"))).abs() < 0.2).ok_or_else(|| format!("a width of {at}"))
}

/// The metals that each cut goes through: the whole job, and the setups of its machine alone.
fn metals(d: &Doc, chain: &[Link], i: usize) -> Vec<Result<usize, String>> {
    let machine = |setup: usize| camcraft_app::setup_mount::machine_of(&d.w, Some(&name(setup)));
    let mut alone = Doc::open(&d.text());
    for other in (1..=chain.len()).filter(|o| machine(*o) != machine(i + 1)) {
        // The refusal names the operation or the folder that is in the way.
        while let Err(why) = DeleteSetup::new(&alone.w, &name(other)) {
            let why = why.to_string();
            let user = why.split('\'').nth(1).unwrap_or_else(|| panic!("{why}"));
            alone.h.execute(&alone.w, DeleteEntity::new(&alone.w, user).unwrap_or_else(|e| panic!("{why}: {e}")));
        }
        alone.delete_setup(other);
    }
    let alone = alone.generated_where_it_can();
    vec![block_of(d, &name(i + 1), chain.len()), block_of(&alone, &name(i + 1), chain.len())]
}

/// What became of one job.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Seen {
    posts: bool,
    /// Held, and the two materials are one of the reasons, or the only one.
    two: bool,
    only_two: bool,
    /// A cut goes through another metal than its feeds are for.
    wrong: bool,
    /// Only so where somebody picked the own stock of a setup between that block and the cut.
    picked: bool,
    /// The simulation gives no body for a cut, by none of the two jobs.
    no_body: bool,
}

/// The second one is why the job is held: the kinds of the gate, or the first words of the refusal.
fn see(chain: &[Link]) -> (Seen, String) {
    let d = job(chain).generated_where_it_can();
    let mut seen = Seen::default();
    for (i, s) in chain.iter().enumerate().filter(|(_, s)| matches!(s.does, Does::Cuts | Does::Beside | Does::Torch)) {
        let found: Vec<usize> = metals(&d, chain, i).into_iter().flatten().collect();
        seen.no_body |= found.is_empty();
        for block in found.into_iter().filter(|b| chain[*b].steel != s.steel) {
            if s.silent || chain[block].silent {
                continue;
            }
            let other = (block + 1..=i).any(|k| chain[k].picked == Some(true));
            (seen.wrong, seen.picked) = (seen.wrong || !other, seen.picked || other);
        }
    }
    let kinds = posting::verification_report(&d.w).kind_names();
    let two = |k: &Option<&str>| *k == Some("one_piece_two_materials");
    let dir = tempfile::tempdir().expect("a folder");
    let posted = posting::post_mounts(&d.w, &dir.path().join("a.nc"));
    seen.posts = posted.is_ok();
    (seen.two, seen.only_two) = (kinds.iter().any(two), !kinds.is_empty() && kinds.iter().all(two));
    let mut why: Vec<&str> = kinds.into_iter().flatten().collect();
    why.dedup();
    if std::env::var_os("CHAIN_WHY").is_some() {
        for (op, _) in camcraft_app::setup::operation_order(&d.w) {
            if let Err(e) = camcraft_app::commands::GenerateOperation::new(&d.w, &op) {
                println!("PATH {}", e.to_string().chars().take(260).collect::<String>());
            }
        }
        posting::verification_report(&d.w).problems.iter().for_each(|p| println!("PROBLEM {}", p.chars().take(220).collect::<String>()));
    }
    let why = if why.is_empty() { posted.err().unwrap_or_default().chars().take(110).collect() } else { why.join(" ") };
    (seen, why)
}

fn words(chain: &[Link]) -> Vec<String> {
    chain.iter().map(|s| format!("{:?}{}{}{}{}", s.does, s.picked.map_or("", |own| if own { "+own" } else { "+takes" }), if s.turned { "+turned" } else { "" }, if s.second { "+B" } else { "" }, if s.steel { ":steel" } else { ":brass" }) + if s.stated { "+stated" } else { "" } + if s.about_z { "+z" } else { "" } + if s.third { "+C" } else { "" } + if s.silent { "+silent" } else { "" } + if s.shares { "+shares" } else { "" }).collect()
}

/// Each way out of each row is pressed too, and each one of the rows that are left. Off where the file runs on `main`.
const PRESS: bool = true;

/// The jobs `from..to`, and how many posted with a cut in another metal. The last number: the ways out that were pressed.
fn run(from: usize, to: usize) -> [usize; 8] {
    let lines = Mutex::new(BTreeMap::new());
    let sum = super::chains::on_threads(to - from, |k| {
        let n = from + k;
        let chain = chain(n);
        let (seen, why) = see(&chain);
        let words: Vec<String> = words(&chain);
        // A way out that fails names its job.
        let press = || super::left_out_answers::press_each_answer(&mut job(&chain), 1);
        // A press on a shared stock changes the other setup too, and the line says so only in part, as on `main`.
        let pressed = if PRESS && seen.two && chain.iter().all(|s| !s.shares) { std::panic::catch_unwind(press).unwrap_or_else(|_| panic!("CHAIN {n}: a way out fails: {}", words.join(", "))) } else { 0 };
        lines.lock().expect("the lock").insert(n, format!("CHAIN {n} | {seen:?} | {why} | {}", words.join(", ")));
        let count = |is: bool| usize::from(is);
        [1, count(seen.posts), count(seen.posts && seen.wrong), count(seen.posts && !seen.wrong && seen.picked), count(seen.posts && seen.no_body), count(seen.two), count(seen.only_two && !seen.wrong), pressed]
    });
    for line in lines.into_inner().expect("the lock").into_values() {
        println!("{line}");
    }
    println!("jobs, posts, wrong, picked, no body, two materials, held for two materials alone and not wrong, ways out pressed: {sum:?}");
    sum
}

#[test]
fn no_chain_posts_a_cut_in_another_metal() {
    // An empty setup takes over, by its page, what is in the vise of another machine: no cut meets two metals.
    assert_eq!(run(4950, 4951)[1], 1);
    // Jobs in which a pick on one machine changes nothing in the program of the other one.
    for n in [3237, 5459, 10595, 11415, 12029] {
        assert_eq!(run(n, n + 1)[2], 0);
    }
    let sum = run(0, 240);
    assert_eq!(sum[2], 0, "{sum:?}");
    assert_eq!(run(FORMS + 3000, FORMS + 3120)[2], 0);
    assert_eq!(run(MORE + 3000, MORE + 3120)[2], 0);
    assert!(sum[1] > 40 && sum[5] > 40, "{sum:?}");
}

#[test]
#[ignore = "many minutes of processor time: run it by hand after a change of the rule"]
fn many_chains() {
    assert_eq!(run(240, 6240)[2], 0);
}

#[test]
#[ignore = "many minutes of processor time: run it by hand after a change of the rule"]
fn many_chains_of_more_forms() {
    assert_eq!(run(FORMS, FORMS + 3000)[2], 0);
}

#[test]
#[ignore = "many minutes of processor time: run it by hand after a change of the rule"]
fn many_chains_with_shared_and_silent_stocks() {
    let all: Vec<Vec<Link>> = (MORE..MORE + 3000).map(chain).collect();
    let has = |of: fn(&Link) -> bool| all.iter().filter(|c| c.iter().any(of)).count();
    println!("jobs with five setups {}, with a stock with no material {}, with one stock for two setups {}", all.iter().filter(|c| c.len() == 5).count(), has(|s| s.silent), has(|s| s.shares));
    assert_eq!(run(MORE, MORE + 3000)[2], 0);
}

/// What the quiet line of the feeds page asks in each setup of the jobs `from..to`: the piece with another material, where
/// the setup states none. As one number.
fn beside(from: usize, to: usize) -> (usize, u64) {
    let lines = Mutex::new(BTreeMap::new());
    super::chains::on_threads(to - from, |k| {
        let chain = chain(from + k);
        let d = job(&chain);
        let says = |i: usize| camcraft_app::stock_one_piece::beside(&d.w, Some(&name(i))).map(|p| p.0.iter().map(|s| format!("{} {:?}", s.setup, s.material)).collect::<Vec<_>>());
        let line = (1..=chain.len()).map(|i| format!("{i} {:?}", says(i))).collect::<Vec<_>>().join(", ");
        lines.lock().expect("the lock").insert(from + k, line);
        [0; 1]
    });
    let lines = lines.into_inner().expect("the lock");
    let sum = lines.iter().flat_map(|(n, line)| format!("{n} {line}").into_bytes()).fold(0xCBF2_9CE4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3));
    let some = lines.values().map(|line| line.matches("Some([").count()).sum();
    println!("BESIDE {from}..{to}: {some} answers, {sum:#018x}");
    (some, sum)
}

/// The numbers are the ones of `main` before the other readings.
#[test]
fn the_line_of_the_feeds_page_is_the_one_of_before() {
    assert_eq!(beside(MORE, MORE + 200), (42, 0x5CBC_CC88_B317_9B1D));
}

#[test]
#[ignore = "minutes of processor time: run it by hand after a change of the rule"]
fn many_lines_of_the_feeds_page_are_the_ones_of_before() {
    assert_eq!(beside(MORE, MORE + 3000), (598, 0xEB89_B99A_0173_973B));
}
