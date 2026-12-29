//! A new document in the window has a real setup from its first second
//! (flow slice 5): `Setup1`, on the user's default machine. It is the state
//! that the document starts in, not an edit: no undo step, no unsaved
//! change.
//!
//! A saved project that names no setup stays as it was saved: its one stock
//! and its one work zero are its setup (`camcraft_app::setup`, the
//! implicit-setup law), and it posts the same bytes. Some posts write the
//! name of a setup in the program, so to give it one would change the
//! program. MCP, the CLI and scripts are not touched.
//!
//! Provenance: our own document law; no vendor material.

use camcraft_app::commands::{CreateSetup, DeleteSetup, ImportModel};
use camcraft_app::{setup, setup_mount, stock_proposal};

use crate::state::{ErrorScope, SetupPage, State, UiTarget};

impl State {
    /// The first setup of the blank document that File > New shows
    /// (`new_document`), and the status line that says it.
    pub(crate) fn start_new_document(&mut self) {
        self.start_with_setup();
        let refused = self.status.contains("See Issues");
        *self.status = match (setup::first(&self.world), refused) {
            (Some(name), true) => format!("new document - {name} has no machine. See Issues."),
            (Some(name), false) => match setup_mount::machine_of(&self.world, Some(&name)) {
                (path, None) if path.is_empty() => format!("new document - {name}, no machine yet"),
                machine => format!("new document - {name} on {}", setup_mount::machine_label(&machine)),
            },
            (None, _) => String::from("new document"),
        };
    }

    /// Give a blank document its first setup, on the default machine of the
    /// user when there is one (`create_setup`: a default that cannot be used
    /// is an Issues row, and the setup has no machine).
    pub(crate) fn start_with_setup(&mut self) {
        if !setup::names(&self.world).is_empty() || !self.history.is_empty() {
            return;
        }
        self.create_setup(None, None);
        // D38: a new project counts in the unit of the preferences.
        if self.session_prefs.library.new_project_inch {
            self.run(crate::state::CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
        }
        self.history.clear();
        self.setups_ui.started = Some(self.history.identity());
    }

    /// [`Self::start_with_setup`] of the document that the window opens with:
    /// the status line keeps what the start said (the theme folder), except
    /// for a default machine that was refused.
    pub(crate) fn start_with_setup_quietly(&mut self) {
        let said = self.status.to_string();
        self.start_with_setup();
        if !self.status.contains("See Issues") {
            *self.status = said;
        }
    }

    /// "New setup": one more setup, with the stock and the work zero of the
    /// active one when `carry` is on. A project that names no setup has one
    /// all the same: it gets its name first (`CreateSetup`'s
    /// materialization, no default machine), in the same undo step.
    pub(crate) fn add_setup(&mut self, carry: bool) {
        self.history.begin_group("New setup");
        if setup::names(&self.world).is_empty() {
            match CreateSetup::new(&self.world, None, None) {
                Ok(first) => self.history.execute(&self.world, first),
                Err(err) => {
                    self.history.rollback_group(&self.world);
                    return self.refuse(ErrorScope::Setup, format!("setup not created: {err}"));
                }
            }
        }
        let from = setup::active(&self.world).filter(|_| carry);
        let had = setup::names(&self.world).len();
        self.create_setup(None, from.as_deref());
        self.history.commit_group();
        self.doc_version += 1;
        // The page of the setup before is of a setup that is not active any more.
        if setup::names(&self.world).len() > had
            && matches!(self.ui_target, UiTarget::SetupNode(..))
            && let Some(new) = setup::active(&self.world)
        {
            self.land_on(UiTarget::SetupNode(new, SetupPage::Settings));
        }
    }

    /// Land the import `command`, and put a proposed stock around the first
    /// model of a new job (`stock_proposal`), in the same undo step. Returns
    /// what the status line says about it.
    pub(crate) fn import_with_stock(&mut self, command: ImportModel, first: bool) -> &'static str {
        self.history.begin_group("Import model");
        self.history.execute(&self.world, command);
        // A project that names no setup keeps its shape: nothing is added to it.
        let new_job = first && setup::active(&self.world).is_some();
        let proposal = new_job.then(|| stock_proposal::propose(&self.world, self.stock_ui.fit_margin)).flatten();
        let proposed = proposal.is_some();
        if let Some(stock) = proposal {
            self.history.execute(&self.world, stock);
            self.history.commit_group();
        } else {
            self.history.cancel_group(); // the import alone is its own step
        }
        self.doc_version += 1;
        if proposed { " - stock proposed around the model" } else { "" }
    }

    /// Delete the setup `name` as one undo step, or say why not.
    pub(crate) fn delete_setup_named(&mut self, name: &str) {
        if let Some(why) = self.only_setup_refusal(name) {
            return self.refuse(ErrorScope::Setup, format!("setup not deleted: {why}"));
        }
        match DeleteSetup::new(&self.world, name) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("deleted setup {name}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("setup not deleted: {err}")),
        }
    }

    /// Why `name` cannot be deleted: it is the one setup of the document, and
    /// something of the document would go with it. An older project, whose
    /// setup only names what the document has, goes back to the unnamed one.
    pub(crate) fn only_setup_refusal(&self, name: &str) -> Option<String> {
        if setup::names(&self.world) != [name] {
            return None;
        }
        let lost = camcraft_app::commands::setup_delete::only_setup_holds(&self.world, name);
        (!lost.is_empty()).then(|| format!("{name} is the only setup, and {} would go with it", lost.join(" and ")))
    }
}

#[cfg(test)]
#[path = "state_first_setup_tests.rs"]
mod tests;
