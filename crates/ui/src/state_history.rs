//! Undo and redo dispatch for `State` (split from `crates/ui/src/state.rs`).

use crate::state::State;

impl State {
    pub(crate) fn apply_undo(&mut self) {
        *self.status = match self.history.try_undo(&self.world) {
            Ok(true) => {
                self.doc_version += 1;
                String::from("undo")
            }
            Ok(false) => String::from("nothing to undo"),
            Err(why) => why.into(),
        };
    }

    pub(crate) fn apply_redo(&mut self) {
        *self.status = if self.history.redo(&self.world) {
            self.doc_version += 1;
            String::from("redo")
        } else {
            String::from("nothing to redo")
        };
    }
}
