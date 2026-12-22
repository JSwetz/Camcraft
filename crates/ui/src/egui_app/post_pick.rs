//! The post picker's list, machine filter, natural sort and selection
//! (#2380, #6077): shows the shipped posts that fit the mounted machine
//! (kind, axis count and control family), puts the machine's named post
//! on top, sorts naturally like the Machines list (#5987), keeps a
//! non-matching saved post selected and marked, shows all posts when the
//! machine or post lacks match data, and keeps every post reachable via
//! "Show all posts".
//!
//! Provenance: our own rule, from PR #2414 (post name resolution) and
//! issue #6077 (machine-aware post filtering); no vendor material.

use std::cmp::Ordering;
use std::path::PathBuf;

use camcraft_app::machine::Machine;
use camcraft_app::posting::{self, FolderScan};
use camcraft_app::schema::PostRef;
use egui::Ui;

use crate::state::{CommandKind, State};

#[path = "post_pick_extra.rs"]
mod extra;
#[path = "post_pick_match.rs"]
mod matching;

#[cfg(test)]
use matching::{fits_spec, spec, MachineFilter, PostSpec};
#[cfg(not(test))]
use matching::MachineFilter;

/// The text after a post's name when its file is not in the post folder.
pub(super) const MISSING: &str = "(file missing)";

/// The text after a saved post's name when it does not match the mounted machine.
pub(super) const NOT_MATCHING: &str = "(does not match machine)";

/// The AccessKit label of the post picker's toggle to show every post.
pub(super) const SHOW_ALL_LABEL: &str = "Show all posts";

/// One built-in entry in the post combo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PostEntry {
    pub name: &'static str,
    pub label: String,
    pub selected: bool,
    pub matches: bool,
}

/// One extra `.cps` entry in the post combo.
pub(super) struct ExtraEntry<'a> {
    pub label: String,
    pub path: &'a PathBuf,
    pub selected: bool,
}

/// What the post combo shows for one document post, folder scan, and machine.
pub(super) struct PostChoice<'a> {
    /// Built-in posts to list, in display order (machine's named post on
    /// top, matching posts naturally sorted, then non-matching if shown).
    pub entries: Vec<PostEntry>,
    /// User / session `.cps` files, naturally sorted.
    pub extra: Vec<ExtraEntry<'a>>,
    /// The combo's selected text: always the post that the program uses.
    pub text: String,
}

fn natural_order(a: &str, b: &str) -> Ordering {
    solidcraft_ui_kit::natural_cmp(a, b).then_with(|| a.cmp(b))
}

/// The list and selection for `current` against `scan` and `machine`.
/// Never switches the document's post; a non-matching saved post stays
/// selected and marked, and a missing post shows [`MISSING`].
pub(super) fn choose<'a>(
    current: &PostRef,
    scan: &'a FolderScan,
    machine: Option<&Machine>,
    show_all: bool,
) -> PostChoice<'a> {
    let filter = MachineFilter::from_machine(machine);
    let wanted = posting::post_name(current).map(posting::aliases::current_name);
    let present: Vec<&'static str> = posting::BUILTINS
        .iter()
        .map(|(n, _)| *n)
        .filter(|n| scan.present.contains(n))
        .collect();

    let named = filter.named_post.as_deref();
    let mut fits_list: Vec<&'static str> = Vec::new();
    let mut non_matching: Vec<&'static str> = Vec::new();
    for &n in &present {
        let matches = matching::fits_builtin(n, &filter);
        let is_selected = wanted == Some(n);
        if matches {
            fits_list.push(n);
        } else if show_all || is_selected {
            non_matching.push(n);
        }
    }
    fits_list.sort_by(|a, b| {
        let a_top = named == Some(*a);
        let b_top = named == Some(*b);
        b_top.cmp(&a_top).then_with(|| natural_order(a, b))
    });
    non_matching.sort_by(|a, b| natural_order(a, b));

    let mut entries = Vec::with_capacity(fits_list.len() + non_matching.len());
    for n in fits_list {
        let selected = wanted == Some(n);
        entries.push(PostEntry { name: n, label: n.to_owned(), selected, matches: true });
    }
    for n in non_matching {
        let selected = wanted == Some(n);
        let label = if selected { format!("{n} {NOT_MATCHING}") } else { n.to_owned() };
        entries.push(PostEntry { name: n, label, selected, matches: false });
    }

    let mut sorted_extra: Vec<&(String, PathBuf)> = scan.extra.iter().collect();
    sorted_extra.sort_by(|a, b| natural_order(&a.0, &b.0));

    let file_sel_path = match current {
        PostRef::File(f) => Some(f.as_str()),
        _ => None,
    };
    let mut extra = Vec::new();
    for (n, p) in sorted_extra {
        let selected = file_sel_path.is_some_and(|f| p.display().to_string() == f);
        let matches = extra::fits_extra(p, &filter);
        if matches || show_all || selected {
            let label = if selected && !matches { format!("{n} {NOT_MATCHING}") } else { n.clone() };
            extra.push(ExtraEntry { label, path: p, selected });
        }
    }

    let text = match (entries.iter().find(|e| e.selected), extra.iter().find(|e| e.selected), wanted) {
        (Some(e), _, _) => e.label.clone(),
        (None, Some(e), _) => e.label.clone(),
        (None, None, Some(w)) => format!("{w} {MISSING}"),
        (None, None, None) => "custom".to_owned(),
    };
    PostChoice { entries, extra, text }
}

/// Draw the post picker row, `"Show all posts"` toggle, and folder errors.
pub(super) fn draw(ui: &mut Ui, state: &mut State, current: &PostRef) {
    let scan = scan();
    let (_, machine) = camcraft_app::machine::of(&state.world);
    let show_id = egui::Id::unique("post_picker_show_all");
    let mut show_all: bool = ui.ctx().data(|d| d.get_temp(show_id)).unwrap_or(false);

    // Keep the actions reachable when a selected file uses most of the row.
    ui.horizontal_wrapped(|ui| {
        let PostChoice { entries, extra, text } = choose(current, &scan, machine.as_ref(), show_all);
        let mut pick: Option<String> = None;
        let mut pick_file: Option<PathBuf> = None;
        let r = egui::ComboBox::from_id_salt("post_registry")
            .truncate()
            .selected_text(text.as_str())
            .show_ui(ui, |ui| {
                let mut had_match = false;
                let mut sep_shown = false;
                for entry in &entries {
                    if entry.matches {
                        had_match = true;
                    } else if had_match && !sep_shown {
                        ui.separator();
                        sep_shown = true;
                    }
                    if ui.selectable_label(entry.selected, &entry.label).clicked() {
                        pick = Some(entry.name.to_owned());
                    }
                }
                if !entries.is_empty() && !extra.is_empty() {
                    ui.separator();
                }
                for e in &extra {
                    if ui.selectable_label(e.selected, &e.label).clicked() {
                        pick_file = Some(e.path.clone());
                    }
                }
            });
        let _ = super::fields::named(r.response.on_hover_text(text.as_str()), "Post");
        let refresh = ui.button("Refresh").on_hover_text("Read the post folder again");
        if super::fields::named(refresh, super::pages::REFRESH_POSTS).clicked() {
            posting::rescan();
        }
        if let Some(name) = pick {
            state.pending.push_back(CommandKind::SelectPostNamed(name));
        }
        if let Some(p) = pick_file {
            state.pending.push_back(CommandKind::SelectPostFile(p));
        }
        if crate::browser_files::button(ui, state.browser_refusal_of(&CommandKind::SelectPostDialog), "Load post (.cps)", "") {
            state.pending.push_back(CommandKind::SelectPostDialog);
        }
        if matches!(current, PostRef::File(_)) && ui.button("Built-in").clicked() {
            state.pending.push_back(CommandKind::SelectPostBuiltin);
        }
    });

    ui.checkbox(&mut show_all, SHOW_ALL_LABEL)
        .on_hover_text("Show every post even when it does not match the mounted machine");
    ui.ctx().data_mut(|d| d.insert_temp(show_id, show_all));

    if let Some(why) = &scan.problem {
        let msg = folder_problem(why);
        super::error_text::error_text(ui, super::colorvision::text_inks(ui, &state.session_prefs).error, &msg);
    }
}

/// The line under the picker when the post folder did not read.
pub(super) fn folder_problem(why: &str) -> String {
    format!("The post folder could not be read: {why}")
}

#[cfg(test)]
thread_local! {
    /// A test's own post folder scan, for this thread only (the shared
    /// scan reads the real folder, and other tests run beside this one).
    pub(super) static SCAN_FOR_TEST: std::cell::RefCell<Option<FolderScan>> = const { std::cell::RefCell::new(None) };
}

/// The post folder as last scanned (a test can set its own on its thread).
pub(super) fn scan() -> FolderScan {
    #[cfg(test)]
    if let Some(s) = SCAN_FOR_TEST.with(|s| s.borrow().clone()) {
        return s;
    }
    with_session(posting::post_scan())
}

/// #2950: the session's own posts (the browser's picks and drops) join
/// the folder's other files, with a label for this session and the
/// unchanged file name as the path used to select the post.
fn with_session(mut scan: FolderScan) -> FolderScan {
    for name in camcraft_app::session_files::post_names() {
        let path = PathBuf::from(&name);
        let label = format!("{name} (this session)");
        if let Some((existing, _)) = scan.extra.iter_mut().find(|(_, p)| *p == path) {
            *existing = label;
        } else {
            scan.extra.push((label, path));
        }
    }
    scan
}

#[cfg(test)]
#[path = "post_pick_tests.rs"]
mod tests;
