//! The ribbon's machine-mode card (#5501, UI revD slice 7c): the small
//! card at the left of the ribbon card showing the active mode icon and
//! name (opening the mode list) and "Machine" under it (opening the
//! active setup's Machine page). When folded, it shows the mode name
//! only. Provenance: our own design notes and the revD mockups of
//! 2026-11-29; no HSMWorks material involved.

use egui::{CornerRadius, FontId, Pos2, Rect, Sense, Ui, Vec2};
use solidcraft_theme::Tokens as KitTokens;
use solidcraft_ui_kit::ribbon as kit;

use crate::machine_modes;
use crate::state::{SetupPage, State, UiTarget};

use crate::egui_app::icons::{Icon, IconSet};
use crate::egui_app::painted;
use crate::egui_app::theme::Tokens;
use crate::egui_app::workspace::card_shadow;

use super::mode_tabs::close_doors;
use super::ribbon_strip::RIBBON_GAP_Y;

/// The AccessKit name prefix of the machine-mode button.
pub(in crate::egui_app) const MODE_NAME: &str = "Machine mode";
/// The painted text of the setup machine picker button.
const MACHINE_TEXT: &str = "Machine";
/// The AccessKit name of the setup machine picker button (avoids colliding
/// with the operation page's "Machine" section tab).
pub(in crate::egui_app) const MACHINE_NAME: &str = "Setup machine";

const CARD_SIDE: f32 = 8.0;
const CARD_GAP: f32 = 6.0;
const ICON_PX: f32 = 16.0;
const ICON_GAP: f32 = 6.0;
const MIN_OPEN_W: f32 = 96.0;
const MIN_FOLDED_W: f32 = 68.0;

/// The caption of the document's active machine mode.
#[must_use]
pub(in crate::egui_app) fn mode_caption(state: &State) -> &'static str {
    let current = camcraft_app::machine::kind_of(&state.world);
    machine_modes::MACHINE_MODES
        .iter()
        .find(|(k, _, _)| *k == current)
        .map_or(MACHINE_TEXT, |(_, c, _)| *c)
}

/// The machine-mode card's width in `ctx` for `caption` and `folded`.
#[must_use]
pub(in crate::egui_app) fn card_width(
    ctx: &egui::Context,
    pal: &Tokens,
    caption: &str,
    folded: bool,
) -> f32 {
    let inset = kit::CARD_INSET;
    let pad_x = (pal.ribbon_tab_pad_x * 0.75).max(8.0);
    let edge = 2.0 * (inset + pad_x);
    let (mode_text_w, machine_text_w) = ctx.fonts_mut(|fonts| {
        let mode_w = fonts
            .layout_no_wrap(caption.to_owned(), FontId::proportional(pal.font_row), pal.text)
            .size()
            .x;
        let machine_w = fonts
            .layout_no_wrap(MACHINE_TEXT.to_owned(), FontId::proportional(pal.font_label), pal.text)
            .size()
            .x;
        (mode_w, machine_w)
    });
    if folded {
        return (mode_text_w + edge).ceil().max(MIN_FOLDED_W);
    }
    let mark = pal.font_label * 0.55;
    let mode_w = mode_text_w + ICON_PX + ICON_GAP + edge;
    let machine_w = machine_text_w + 4.0 + mark + edge;
    mode_w.max(machine_w).ceil().max(MIN_OPEN_W)
}

/// The machine-mode card rect at the left of `panel`.
#[must_use]
pub(in crate::egui_app) fn card_rect(
    ctx: &egui::Context,
    panel: Rect,
    pal: &Tokens,
    caption: &str,
    folded: bool,
) -> Rect {
    let w = card_width(ctx, pal, caption, folded).min((panel.width() - 2.0 * CARD_SIDE).max(0.0));
    Rect::from_min_max(
        Pos2::new(panel.left() + CARD_SIDE, panel.top() + RIBBON_GAP_Y),
        Pos2::new(panel.left() + CARD_SIDE + w, panel.bottom() - RIBBON_GAP_Y),
    )
}

/// The ribbon card rect to the right of `mode_card` inside `panel`.
#[must_use]
pub(in crate::egui_app) fn ribbon_rect(panel: Rect, mode_card: Rect) -> Rect {
    let left = (mode_card.right() + CARD_GAP).min(panel.right() - CARD_SIDE);
    Rect::from_min_max(
        Pos2::new(left, panel.top() + RIBBON_GAP_Y),
        Pos2::new(panel.right() - CARD_SIDE, panel.bottom() - RIBBON_GAP_Y),
    )
}

/// Draw the machine-mode card in `card` and its mode list dropdown when open.
pub(super) fn draw(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    icons: Option<&IconSet>,
    card: Rect,
) {
    {
        let p = ui.painter();
        let r = CornerRadius::same(pal.radius_window);
        p.add(egui::Shape::Rect(card_shadow(pal).as_shape(card, r)));
        p.rect(card, r, pal.ink, egui::Stroke::new(1.0, pal.border), egui::StrokeKind::Inside);
    }
    let caption = mode_caption(state);
    let inset = kit::CARD_INSET;
    let inner = card.shrink(inset);
    let mode_id = ui.scope_id().with("ribbon-mode");
    let open = state.ribbon_view.mode_open;

    if state.ribbon_view.folded {
        let kt = KitTokens::get();
        let corner = kt.radius_lg.saturating_sub(inset as u8).max(kt.radius_sm / 2);
        let resp = ui.interact(inner, mode_id, Sense::click());
        let p = ui.painter();
        if open || resp.is_pointer_button_down_on() {
            p.rect_filled(inner, corner, pal.selection_bg);
        } else if resp.hovered() {
            p.rect_filled(inner, corner, pal.field_hover);
        }
        let galley = p.layout_no_wrap(caption.to_owned(), FontId::proportional(pal.font_row), pal.text);
        let pos = Pos2::new(inner.center().x - galley.size().x * 0.5, inner.center().y - galley.size().y * 0.5);
        p.galley(pos, galley, pal.text);
        let name = format!("{MODE_NAME}: {caption}");
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        let clicked = resp.clicked();
        resp.on_hover_text(format!("{caption} workspace - pick the machine mode (undoable)"));
        if clicked {
            close_doors(state);
            state.ribbon_view.mode_open = !open;
        }
        mode_list(ui, state, pal, card, mode_id);
        return;
    }

    let sub_h = (pal.row_height + 2.0).min((inner.height() * 0.42).max(16.0));
    let gap = 3.0;
    let mode_rect = Rect::from_min_max(
        inner.min,
        Pos2::new(inner.right(), (inner.bottom() - sub_h - gap).max(inner.top() + 16.0)),
    );
    let machine_rect = Rect::from_min_max(
        Pos2::new(inner.left(), (mode_rect.bottom() + gap).min(inner.bottom())),
        inner.max,
    );

    // Mode button: icon + mode name.
    let resp = ui.interact(mode_rect, mode_id, Sense::click());
    {
        let p = ui.painter();
        if open || resp.is_pointer_button_down_on() {
            p.rect_filled(mode_rect, pal.radius_widget, pal.selection_bg);
        } else if resp.hovered() {
            p.rect_filled(mode_rect, pal.radius_widget, pal.field_hover);
        }
        let galley = p.layout_no_wrap(caption.to_owned(), FontId::proportional(pal.font_row), pal.text);
        let total_w = ICON_PX + ICON_GAP + galley.size().x;
        let start_x = (mode_rect.center().x - total_w * 0.5).max(mode_rect.left() + 4.0);
        if let Some(tex) = icons.and_then(|s| s.texture(Icon::Machine)) {
            let icon_rect = Rect::from_min_size(
                Pos2::new(start_x, mode_rect.center().y - ICON_PX * 0.5),
                Vec2::splat(ICON_PX),
            );
            p.image(tex.id(), icon_rect, painted::UV_FULL, pal.ribbon_ink);
        }
        let text_pos = Pos2::new(start_x + ICON_PX + ICON_GAP, mode_rect.center().y - galley.size().y * 0.5);
        p.galley(text_pos, galley, pal.text);
    }
    let name = format!("{MODE_NAME}: {caption}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let mode_clicked = resp.clicked();
    resp.on_hover_text(format!("{caption} workspace - pick the machine mode (undoable)"));
    if mode_clicked {
        close_doors(state);
        state.ribbon_view.mode_open = !open;
    }

    // Subtle divider between mode selector and setup machine picker.
    let div_y = mode_rect.bottom() + gap * 0.5;
    ui.painter().line_segment(
        [Pos2::new(inner.left() + 4.0, div_y), Pos2::new(inner.right() - 4.0, div_y)],
        egui::Stroke::new(1.0, pal.border),
    );

    // Setup machine picker button: "Machine ▾".
    let machine_id = ui.scope_id().with("ribbon-mode-machine");
    let mresp = ui.interact(machine_rect, machine_id, Sense::click());
    {
        let p = ui.painter();
        if mresp.is_pointer_button_down_on() {
            p.rect_filled(machine_rect, pal.radius_widget, pal.selection_bg);
        } else if mresp.hovered() {
            p.rect_filled(machine_rect, pal.radius_widget, pal.field_hover);
        }
        let ink = if mresp.hovered() { pal.text } else { pal.text_dim };
        let galley = p.layout_no_wrap(MACHINE_TEXT.to_owned(), FontId::proportional(pal.font_label), ink);
        let mark = pal.font_label * 0.55;
        let mark_gap = 4.0;
        let total_w = galley.size().x + mark_gap + mark;
        let text_x = machine_rect.center().x - total_w * 0.5;
        p.galley(
            Pos2::new(text_x, machine_rect.center().y - galley.size().y * 0.5),
            galley,
            ink,
        );
        let mx = text_x + total_w - mark * 0.5;
        let my = machine_rect.center().y;
        p.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(mx - mark * 0.5, my - mark * 0.25),
                Pos2::new(mx + mark * 0.5, my - mark * 0.25),
                Pos2::new(mx, my + mark * 0.35),
            ],
            ink,
            egui::Stroke::NONE,
        ));
    }
    mresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, MACHINE_NAME));
    let machine_clicked = mresp.clicked();
    mresp.on_hover_text("Open the active setup's Machine page (choose or load a machine)");
    if machine_clicked {
        close_doors(state);
        state.ribbon_view.mode_open = false;
        let setup = camcraft_app::setup::active(&state.world).unwrap_or_default();
        crate::actions::target(state, UiTarget::SetupNode(setup, SetupPage::Machine));
    }

    mode_list(ui, state, pal, card, mode_id);
}

/// The machine-mode list under the card: one row per mode in
/// `machine_modes::MACHINE_MODES`. A row switches the workspace through
/// `machine_modes::set_machine_mode`; a press outside or Escape closes it.
fn mode_list(ui: &mut Ui, state: &mut State, pal: &Tokens, card: Rect, button_id: egui::Id) {
    let base = ui.scope_id().with("ribbon-mode-list");
    if !state.ribbon_view.mode_open {
        ui.data_mut(|d| d.remove_temp::<bool>(base));
        return;
    }
    let g = pal.dropdown();
    let row_h = pal.row_height;
    let current = camcraft_app::machine::kind_of(&state.world);
    let panel = Rect::from_min_size(
        Pos2::new(card.left(), card.bottom() + g.gap),
        Vec2::new(g.menu_width, row_h * machine_modes::MACHINE_MODES.len() as f32),
    );
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        state.ribbon_view.mode_open = false;
        ui.data_mut(|d| d.remove_temp::<bool>(base));
        ui.memory_mut(|m| m.request_focus(button_id));
        return;
    }
    let started = ui.data_mut(|d| d.get_temp::<bool>(base)).unwrap_or(false);
    if !started {
        let at = machine_modes::MACHINE_MODES.iter().position(|(k, _, _)| *k == current).unwrap_or(0);
        ui.memory_mut(|m| m.request_focus(base.with(at)));
    }
    let rows = machine_modes::MACHINE_MODES.len();
    let mut picked = None;
    egui::Area::new(base)
        .fixed_pos(panel.min)
        .order(egui::Order::Foreground)
        .movable(false)
        .show(ui.ctx(), |ui| {
            let p = ui.painter();
            p.rect_filled(panel, pal.radius_menu, pal.ink);
            p.rect_stroke(panel, pal.radius_menu, egui::Stroke::new(1.0, pal.border), egui::StrokeKind::Outside);
            for (k, (kind, caption, machine)) in machine_modes::MACHINE_MODES.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(panel.left(), panel.top() + k as f32 * row_h),
                    Vec2::new(panel.width(), row_h),
                );
                let resp = ui.interact(r, base.with(k), Sense::click());
                let active = *kind == current;
                if resp.has_focus() {
                    ui.data_mut(|d| d.insert_temp(base, true));
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(resp.id, egui::EventFilter { vertical_arrows: true, ..Default::default() });
                    });
                    let step = ui.input_mut(|inp| {
                        if inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                            1_isize
                        } else if inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                            -1
                        } else {
                            0
                        }
                    });
                    let to = if step > 0 { (k + 1).min(rows - 1) } else if step < 0 { k.saturating_sub(1) } else { k };
                    if to != k {
                        ui.memory_mut(|m| m.request_focus(base.with(to)));
                    }
                    p.rect_stroke(r, 0.0, egui::Stroke::new(1.0, pal.text_dim), egui::StrokeKind::Inside);
                }
                if resp.hovered() {
                    p.rect_filled(r, 0.0, pal.field_hover);
                } else if active {
                    p.rect_filled(r, 0.0, pal.selection_bg);
                }
                painted::menu_item(&resp, caption, true, Some(active));
                p.text(
                    r.left_center() + Vec2::new(g.pad_x, 0.0),
                    egui::Align2::LEFT_CENTER,
                    *caption,
                    egui::FontId::proportional(pal.font_row),
                    pal.text,
                );
                let clicked = resp.clicked();
                resp.on_hover_text(format!("{caption} workspace - mounts {machine} (undoable)"));
                if clicked {
                    picked = Some(*kind);
                }
            }
        });
    if let Some(kind) = picked {
        machine_modes::set_machine_mode(state, kind);
        state.ribbon_view.mode_open = false;
        ui.data_mut(|d| d.remove_temp::<bool>(base));
        return;
    }
    let outside = ui.input(|i| {
        i.pointer.button_pressed(egui::PointerButton::Primary)
            && i.pointer
                .interact_pos()
                .is_none_or(|p| !card.contains(p) && !panel.contains(p))
    });
    if outside {
        state.ribbon_view.mode_open = false;
        ui.data_mut(|d| d.remove_temp::<bool>(base));
    }
}
