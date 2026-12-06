//! The ribbon strip: one card (#5500, revD) with the tab row, the painted
//! cells of the active workflow tab, captions under the groups, dividers,
//! the door dropdowns and the build badge, split from panes.rs (#4393);
//! our own design notes and the revD mockups of 2026-11-29.

use egui::{Rect, Sense, Ui};

use crate::build_info;
use crate::state::State;

use crate::egui_app::icons::IconSet;
use crate::egui_app::layout;
use crate::egui_app::painted;
use crate::egui_app::theme::{self, Tokens};
use crate::egui_app::workspace::card_shadow;

use super::cmd::{Cmd, text_of, tip_of};
use super::gates::{enabled, follow_gate, icon_of, toggled};
use super::mode_card;
use super::mode_tabs::tab_row;
use super::ribbon_layout::{ribbon_cells, view_rows_of};
use super::run::{run_cmd, toggle_pin};
use super::section_drop::section_drop;
use super::workflow::{door_tab, tab_plan};

/// The gap above and below the ribbon cards. revD shows 6 and 8; 2 keeps
/// the 1366 x 768 page laws (the Contour page's Boundary row above its
/// footer), which had 5 points of room for the whole card.
pub(in crate::egui_app) const RIBBON_GAP_Y: f32 = 2.0;

/// The window height under which the ribbon drops its row of group names:
/// below revD's 768 (less a test harness's 16-point frame margin) the
/// pages under it keep their room (the 1280 x 720 page laws), and the
/// buttons, their labels and the tabs stay.
pub(in crate::egui_app) const CAPTIONS_FROM_H: f32 = 740.0;

/// The ribbon panel's height in a window `window_h` tall: the card
/// (`theme::ribbon_h`, without the group-name row below
/// `CAPTIONS_FROM_H`) and `RIBBON_GAP_Y` above and below it (the gap to
/// the application bar and to the cards under it).
#[cfg(test)]
#[must_use]
pub fn ribbon_panel_h(pal: &Tokens, window_h: f32) -> f32 {
    ribbon_panel_h_for(pal, window_h, false)
}

/// `ribbon_panel_h` with the fold state (#5499): a folded ribbon is its
/// tab row and the gaps; the view gains the rest.
#[must_use]
pub fn ribbon_panel_h_for(pal: &Tokens, window_h: f32, folded: bool) -> f32 {
    if folded {
        return pal.ribbon_tab_h + 2.0 * RIBBON_GAP_Y;
    }
    let card = if window_h >= CAPTIONS_FROM_H {
        theme::ribbon_h(pal)
    } else {
        theme::ribbon_h(pal) - pal.ribbon_caption_gap - pal.ribbon_caption_row_h
    };
    card + 2.0 * RIBBON_GAP_Y
}

/// The ribbon card inside the panel rect `panel` for `state` and `pal`.
#[cfg(test)]
#[must_use]
pub(in crate::egui_app) fn card_rect_for(
    ctx: &egui::Context,
    panel: Rect,
    state: &State,
    pal: &Tokens,
) -> Rect {
    let mode = mode_card::card_rect(ctx, panel, pal, mode_card::mode_caption(state), state.ribbon_view.folded);
    mode_card::ribbon_rect(panel, mode)
}

/// The ribbon: the ground of the panel, the machine-mode card at the left
/// (#5501), and the ribbon card next to it with the shadow, the corner
/// radius and the rim of the Browser and Properties cards
/// (`workspace::cards`). In the ribbon card, the tab row and the active
/// tab's cells, all from `ribbon_cells`'s geometry. Each cell carries its
/// bundled glyph, or the painted fallback headless.
pub fn ribbon(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    icons: Option<&IconSet>,
) {
    let panel = Rect::from_min_size(ui.cursor().min, ui.available_size());
    let mode_rect = mode_card::card_rect(
        ui.ctx(),
        panel,
        pal,
        mode_card::mode_caption(state),
        state.ribbon_view.folded,
    );
    let rect = mode_card::ribbon_rect(panel, mode_rect);
    // The group names stand under the buttons when the panel holds their
    // row (`ribbon_panel_h`); the panel's own edge may take a point or two.
    let captioned = rect.height() + pal.ribbon_caption_row_h * 0.5 >= theme::ribbon_h(pal);
    {
        let p = ui.painter();
        p.rect_filled(panel, 0.0, pal.viewport);
    }
    mode_card::draw(ui, state, pal, icons, mode_rect);
    {
        let p = ui.painter();
        let r = egui::CornerRadius::same(pal.radius_window);
        p.add(egui::Shape::Rect(card_shadow(pal).as_shape(rect, r)));
        p.rect(rect, r, pal.ink, egui::Stroke::new(1.0, pal.border), egui::StrokeKind::Inside);
    }
    let base = ui.scope_id().with("ribbon");
    let machine = camcraft_app::machine::kind_of(&state.world);
    // Opening an operation selects the tab of its family (view state); a
    // door that is open stands on its own tab.
    let op = state.op_ui.name.clone();
    let kind = state.op_ui.params.kind();
    state.ribbon_view.follow(&op, kind);
    if let Some(tab) = door_tab(state) {
        state.ribbon_view.tab = Some(tab);
    }
    let band = Rect::from_min_max(
        rect.min,
        egui::Pos2::new(rect.right(), rect.top() + pal.ribbon_tab_h),
    );
    // #5499: S puts the focus in the command search (no text field typing).
    super::ribbon_search_ui::take_key(ui, state);
    // The tabs and their "»" door stop left of the search field and Fold.
    let right = band.right() - super::ribbon_search_ui::reserved_width(ui, pal, band);
    let tabs_right = tab_row(ui, state, pal, band, right);
    // #5499: the command search and Fold / Open stand at the band's right.
    let right_left = super::ribbon_search_ui::right_end(ui, state, pal, icons, band, tabs_right + pal.item_spacing_x);
    // #5232: Settings, Home and Donate moved to the application bar; the
    // update notice keeps the band's right end, left of the search.
    crate::egui_app::update_notice::draw(
        ui,
        state,
        pal,
        band,
        tabs_right + pal.item_spacing_x,
        right_left - pal.item_spacing_x,
    );
    // A folded ribbon is its tab row (#5499): no cells, captions or doors.
    if state.ribbon_view.folded {
        super::mode_tabs::close_doors(state);
        ui.allocate_rect(panel, Sense::hover());
        return;
    }
    let body = Rect::from_min_max(egui::Pos2::new(rect.left(), band.bottom()), rect.max);
    // The plan is read fresh every frame from the facts it is a function
    // of - the tab, the document's machine and its pins (M6.2). No cached
    // shape: a machine mount or an unpin cannot leave a stale group.
    let tab = state.ribbon_view.active(machine);
    let plan = tab_plan(tab, machine, &camcraft_app::ribbon::pinned_of(&state.world));
    let (cells, captions, dividers, drops) = ribbon_cells(rect, pal, &plan);
    // Self-heal first: a folded-away door (window widened, pin moved a
    // cell inline, document swapped) must not leave `ribbon_more`
    // naming a button that no longer exists.
    if let Some(s) = state.ribbon_more
        && !cells.iter().any(|cell| cell.cmd == Cmd::More(s))
    {
        state.ribbon_more = None;
    }
    let before = state.ribbon_more;
    for cell in &cells {
        let c = cell.cmd;
        let resp = painted::cell(
            ui,
            base.with(cell.salt),
            cell.rect,
            &text_of(c),
            pal,
            enabled(c, state),
            toggled(c, state),
            icon_of(c).and_then(|i| icons.and_then(|s| s.texture(i))),
        );
        // The pin gesture lives at the cell, not in a command: the
        // right-click that answers it names itself in every live tip
        // (tip_of), and its law - layout rides the document, undo
        // replays cuts - is ROADMAP M6.2's, recorded in RECOMMENDED.md.
        // Read before `on_hover_text` moves the response into the
        // tooltip wiring.
        let fired = resp.clicked() && enabled(c, state);
        // A dark Create cell that gets clicked is not a dead pixel:
        // the refusal speaks (gate_note), the same answer the
        // dropdown rows give. Hover already taught it; the click
        // proves it.
        let gated = resp.clicked() && !fired && matches!(c, Cmd::Create(_));
        let pin = resp.secondary_clicked();
        let tip = tip_of(c, state);
        let name = super::cmd::access_name(c);
        ui.ctx().accesskit_node_builder(resp.id, |b| {
            b.set_description(tip.as_str());
            if let Some(name) = name {
                b.set_label(name);
            }
        });
        resp.on_hover_text(tip);
        if fired {
            run_cmd(c, state);
        }
        if gated {
            follow_gate(c, state);
        }
        if let (Cmd::Create(i), true) = (c, pin) {
            toggle_pin(state, i);
        }
    }
    // Group captions (#948): under each group's cells when they fit the
    // group's span and its GAP / 2 bleed (ribbon_layout). A single-door group (Milling 2D, Drilling ...) is one
    // narrow cell that already names its section, so its caption is
    // skipped rather than run under the neighbour's.
    let caption_top = body.top() + pal.ribbon_cell_top_gap + pal.cell_h + pal.ribbon_caption_gap;
    if captioned {
        for (mid, width, title) in captions {
            painted::caption(ui, mid, width, title, body, pal, caption_top);
        }
    }
    // The dividers part the cells and stop above the caption row: a
    // caption may bleed GAP / 2 past its span (ribbon_layout, #659).
    // `divider` ends its line 4 px above the rect's bottom.
    let cells_band = Rect::from_min_max(body.min, egui::Pos2::new(body.right(), caption_top + 4.0));
    for dx in dividers {
        painted::divider(ui.painter(), dx, cells_band, pal);
    }
    section_drop(ui, state, pal, base, &drops, before);
    // The View door's dropdown (layout.rs): the panel toggles and the
    // layout reset, same popup law as the doors above.
    if state.ribbon_view_open {
        match cells.iter().find(|c| c.cmd == Cmd::View) {
            None => {
                debug_assert!(false, "ribbon: view door missing from the bar");
                diag_warn!("ribbon: closing a view list whose button is gone");
                state.ribbon_view_open = false;
            }
            Some(cell) => {
                let rows = view_rows_of(cell.rect, rect, pal);
                layout::view_drop(ui, state, pal, base.with("view-drop"), cell.rect, &rows);
            }
        }
    }
    // The Theme door's dropdown (#441): theme_drop.rs, same popup law.
    if state.ribbon_theme_open {
        match cells.iter().find(|c| c.cmd == Cmd::Theme) {
            None => {
                debug_assert!(false, "ribbon: theme door missing from the bar");
                diag_warn!("ribbon: closing a theme list whose button is gone");
                state.ribbon_theme_open = false;
            }
            Some(cell) => {
                let rows = crate::egui_app::theme_drop::rows_of(state, cell.rect, body, pal);
                crate::egui_app::theme_drop::show(ui, state, pal, base.with("theme-drop"), cell.rect, &rows);
            }
        }
    }
    // The recent-files lists under Open and Model (#662): recent_drop.rs.
    crate::egui_app::recent_drop::draw(ui, state, pal, base.with("recent-drop"), &cells, body);
    // The source/build label is the rightmost toolbar item. At small window
    // widths it contracts to version plus source, then version alone; the
    // full text remains available on hover.
    let badge_left = cells.last().map_or(body.left(), |cell| cell.rect.right()) + 8.0;
    let badge_rect = Rect::from_min_max(
        egui::Pos2::new(badge_left, body.top()),
        egui::Pos2::new(body.right() - 8.0, body.bottom()),
    );
    let lines = if badge_rect.width() >= 285.0 {
        Some(build_info::toolbar_lines(false))
    } else if badge_rect.width() >= 145.0 {
        Some(build_info::toolbar_lines(true))
    } else if badge_rect.width() >= 50.0 {
        Some((build_info::toolbar_version(), String::new()))
    } else {
        None
    };
    if let Some((top, bottom)) = lines {
        let (full_top, full_bottom) = build_info::toolbar_lines(false);
        ui.interact(badge_rect, base.with("build-info"), Sense::hover())
            .on_hover_text(format!("{full_top}\n{full_bottom}"));
        let painter = ui.painter().with_clip_rect(badge_rect);
        let y = badge_rect.center().y;
        painter.text(
            egui::Pos2::new(badge_rect.right(), y - 8.0),
            egui::Align2::RIGHT_CENTER,
            top,
            egui::FontId::proportional(pal.font_row),
            pal.text_dim,
        );
        if !bottom.is_empty() {
            painter.text(
                egui::Pos2::new(badge_rect.right(), y + 8.0),
                egui::Align2::RIGHT_CENTER,
                bottom,
                egui::FontId::proportional(pal.font_row),
                pal.text_dim,
            );
        }
    }
    ui.allocate_rect(panel, Sense::hover());
}
