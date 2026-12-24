//! #2587: the 3D pane of the window in a plain egui context. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs and src/window.
//!
//! Provenance: our own tests over our own fixtures.

use std::time::Duration;

use camcraft_simview::playback::Playback;
use camcraft_simview::viewer::{Job, Model};
use camcraft_simview::window::Window;
use egui::{Event, Id, PointerButton, Pos2, RawInput, Rect, Shape};

use super::playback::loaded;

/// Draw one frame and give the texts it painted, each with its place.
fn frame(ctx: &egui::Context, window: &mut Window, events: Vec<Event>) -> Vec<(String, Rect)> {
    fn texts(shape: &Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(t) => out.push((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()))),
            Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))),
        events,
        ..Default::default()
    };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let mut out = Vec::new();
    full.shapes.iter().for_each(|s| texts(&s.shape, &mut out));
    out
}

fn words(ctx: &egui::Context, window: &mut Window) -> String {
    frame(ctx, window, Vec::new()).into_iter().map(|(t, _)| t + "\n").collect()
}

fn press(ctx: &egui::Context, window: &mut Window, pos: Pos2) {
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(ctx, window, vec![Event::PointerMoved(pos)]);
    frame(ctx, window, vec![button(true)]);
    frame(ctx, window, vec![button(false)]);
    frame(ctx, window, vec![Event::PointerGone]);
}

fn place(ctx: &egui::Context, window: &mut Window, label: &str) -> Rect {
    let painted = frame(ctx, window, Vec::new());
    painted.iter().find(|(t, _)| t == label).unwrap_or_else(|| panic!("{label:?} is not painted: {painted:?}")).1
}

fn button(ctx: &egui::Context, window: &mut Window, label: &str) {
    let pos = place(ctx, window, label).center();
    press(ctx, window, pos);
}

fn open(model: Model) -> (egui::Context, Window) {
    let mut window = Window::new("part.nc".to_owned(), Job::spawn(move || Ok(model)));
    let ctx = egui::Context::default();
    for _ in 0..2000 {
        frame(&ctx, &mut window, Vec::new());
        if window.model().is_some() {
            frame(&ctx, &mut window, Vec::new());
            return (ctx, window);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the check did not end");
}

fn playback(window: &Window) -> &Playback {
    window.model().and_then(Model::playback).and_then(Result::ok).expect("a playback")
}

/// Frames until the settled picture of move `at` is shown.
fn drawn(ctx: &egui::Context, window: &mut Window, at: usize) -> (u32, Vec<u8>) {
    let mut last = None;
    for _ in 0..6000 {
        frame(ctx, window, Vec::new());
        // Over 400 points wide: the full picture, not the one of a moving eye.
        if let Some(p) = window.picture().filter(|p| p.at == at && p.w > 400) {
            if last.as_ref() == Some(&p.shade) {
                return (p.w, p.shade.clone());
            }
            last = Some(p.shade.clone());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("no picture of move {at}: {:?}", window.picture().map(|p| (p.at, p.w)));
}

#[test]
fn the_controls_play_step_scrub_and_change_the_speed() {
    let (ctx, mut window) = open(loaded("pane-controls.nc", ""));
    let painted = words(&ctx, &mut window);
    for want in ["Play", "Step back", "Step forward", "Fit view", "x1", "x64", "Move 1 of 5, line 8", "not machine time", "Material only, not a check"] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
    button(&ctx, &mut window, "Step forward");
    assert_eq!(playback(&window).transport.position(), 1.0);
    assert!(words(&ctx, &mut window).contains("Move 2 of 5, line 9"));
    button(&ctx, &mut window, "Step back");
    assert_eq!(playback(&window).transport.position(), 0.0);
    button(&ctx, &mut window, "x16");
    assert_eq!(playback(&window).transport.factor(), 16);
    button(&ctx, &mut window, "x1");
    button(&ctx, &mut window, "Play");
    assert!(playback(&window).transport.playing());
    let from = playback(&window).transport.position();
    frame(&ctx, &mut window, Vec::new());
    assert!(playback(&window).transport.position() > from);
    button(&ctx, &mut window, "Pause");
    let at = playback(&window).transport.position();
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(playback(&window).transport.position(), at);
    // The middle of the slider, which stands left of "Fit view".
    let fit = place(&ctx, &mut window, "Fit view");
    let gap = ctx.global_style().spacing.item_spacing.x + ctx.global_style().spacing.button_padding.x;
    let half = ctx.global_style().spacing.slider_width / 2.0;
    press(&ctx, &mut window, Pos2::new(fit.left() - gap - half, fit.center().y));
    let position = playback(&window).transport.position();
    assert!((2.0..3.0).contains(&position), "{position}");
}

#[test]
fn the_program_marks_the_line_of_the_tool_and_scrolls_to_it_while_it_plays() {
    // 200 lines before the slot's end put the last moves far down.
    let extra = "(x)\n".repeat(200) + "G0 Z10.\nG0 X0.\n";
    let (ctx, mut window) = open(loaded("pane-scroll.nc", &extra));
    assert!(window.drawn_lines().contains(&7), "{:?}", window.drawn_lines());
    button(&ctx, &mut window, "Play");
    for _ in 0..600 {
        frame(&ctx, &mut window, Vec::new());
    }
    assert!(!playback(&window).transport.playing(), "at the end");
    assert!(window.drawn_lines().contains(&212), "{:?}", window.drawn_lines());
    button(&ctx, &mut window, "Step back");
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("line 213") && painted.contains(">\n"), "{painted}");
}

#[test]
fn a_click_on_a_finding_seeks_and_pauses() {
    let (ctx, mut window) = open(loaded("pane-finding.nc", "G0 Z10.\nG0 X350.\n"));
    let fail = window
        .model()
        .expect("done")
        .findings()
        .iter()
        .position(|f| f.lines.as_ref().and_then(|l| l.first()) == Some(13))
        .expect("line 13");
    button(&ctx, &mut window, "x1");
    button(&ctx, &mut window, "Play");
    let pos = ctx.read_response(Id::unique(("sim-finding", fail))).expect("the row").rect.center();
    press(&ctx, &mut window, pos);
    assert_eq!((playback(&window).line(), playback(&window).transport.playing()), (Some(13), false));
    assert!(words(&ctx, &mut window).contains("line 13"));
}

#[test]
fn the_picture_changes_after_a_cut() {
    let (ctx, mut window) = open(loaded("pane-picture.nc", ""));
    let (w, uncut) = drawn(&ctx, &mut window, 0);
    assert!(uncut.iter().any(|s| *s > 0));
    for _ in 0..5 {
        button(&ctx, &mut window, "Step forward");
    }
    let (same, cut) = drawn(&ctx, &mut window, 5);
    assert_eq!(same, w);
    let changed = uncut.iter().zip(&cut).filter(|(a, b)| a != b).count();
    assert!(changed > 1000, "{changed}");
    assert_eq!(window.exit_code(), 3);
    // A window at rest asks for no further frame.
    let idle = (0..200).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        frame(&ctx, &mut window, Vec::new());
        !ctx.has_requested_repaint()
    });
    assert!(idle, "the pane repaints for ever");
}

#[test]
fn a_drag_turns_the_eye_and_fit_view_brings_it_back() {
    let (ctx, mut window) = open(loaded("pane-eye.nc", ""));
    let first = window.camera().expect("a camera");
    let at = ctx.read_response(Id::unique("sim-picture")).expect("the pane").rect.center();
    let button_at = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let to = at + egui::vec2(80.0, 30.0);
    frame(&ctx, &mut window, vec![Event::PointerMoved(at)]);
    frame(&ctx, &mut window, vec![button_at(at, true)]);
    frame(&ctx, &mut window, vec![Event::PointerMoved(to)]);
    frame(&ctx, &mut window, vec![button_at(to, false)]);
    let turned = window.camera().expect("a camera");
    assert!(turned.azimuth < first.azimuth && turned.elevation > first.elevation, "{turned:?}");
    button(&ctx, &mut window, "Fit view");
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(window.camera(), Some(first));
}

#[test]
fn a_refused_seed_is_shown_in_full_with_the_findings_still_there() {
    let model = loaded("pane-refused.nc", "G55\nG0 X0. Y0. Z10.\n");
    let why = model.playback().and_then(Result::err).expect("refused").to_owned();
    let verdict = model.verdict().to_owned();
    let (ctx, mut window) = open(model);
    let painted = words(&ctx, &mut window);
    for want in ["No 3D playback of this program", &why, &verdict, "do not change", "G0 X-30. Y0. Z10."] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
    // The last line of the refusal ends above the listing: none of it is cut.
    let last = place(&ctx, &mut window, "The findings and the result above do not change.");
    let first = ctx.read_response(Id::unique(("sim-line", 1_usize))).expect("the first row").rect;
    assert!(last.bottom() <= first.top(), "{last:?} {first:?}");
    assert!(!painted.contains("Play\n") && window.picture().is_none(), "{painted}");
    // The refusal takes little height: the listing keeps most of the window.
    assert!(window.drawn_lines().len() > 16, "{:?}", window.drawn_lines());
    assert!(ctx.read_response(Id::unique(("sim-finding", 0_usize))).is_some());
}
