//! `u`: undo for the layout. Every change made from the dashboard (adding, removing, moving,
//! resizing, reshaping, pinning, arranging) keeps how the widgets were before it, and `u` goes
//! back one change at a time. Widget settings and the theme aren't part of it.

use super::App;
use crate::Dash;
use crate::layout::Snapshot;
use crate::tiles::Kind;
use std::cell::RefCell;
use std::rc::Rc;

/// How many changes back `u` can go.
const DEPTH: usize = 50;

#[derive(Default)]
pub(super) struct History {
    /// What each change was ("remove Wi-Fi"), and the layout before it; the newest last.
    entries: RefCell<Vec<(String, Snapshot<Kind>)>>,
    /// The run of changes the last one belongs to (one move mode, a row of arranges): the
    /// changes of a run go back together.
    run: RefCell<Option<String>>,
}

impl App {
    /// Keep `before` as the way back from a change, `label`led for the toast. A change in the
    /// same `run` as the one before it is part of that one.
    pub(super) fn record(&self, label: &str, run: Option<&str>, before: Snapshot<Kind>) {
        let mut run_now = self.history.run.borrow_mut();
        if run.is_some() && run_now.as_deref() == run {
            return;
        }
        *run_now = run.map(String::from);
        let mut entries = self.history.entries.borrow_mut();
        entries.push((label.to_string(), before));
        if entries.len() > DEPTH {
            entries.remove(0);
        }
        drop(entries);
        self.ui().set_can_undo(true);
    }

    /// A new run starts: the next change is one of its own, even of the same kind.
    pub(super) fn end_run(&self) {
        *self.history.run.borrow_mut() = None;
    }

    /// config.kdl changed under us: what we kept no longer fits it.
    pub(super) fn forget_history(&self) {
        self.history.entries.borrow_mut().clear();
        self.end_run();
        self.ui().set_can_undo(false);
    }

    pub(super) fn undo(&self) {
        let last = self.history.entries.borrow_mut().pop();
        self.end_run();
        let ui = self.ui();
        ui.set_can_undo(!self.history.entries.borrow().is_empty());
        let Some((label, before)) = last else {
            self.toast("Nothing to undo");
            return;
        };
        self.layout.borrow_mut().board.restore(before);
        self.clear_arrange_result();
        self.layout_changed();
        self.refresh_settings();
        self.refresh_arrange();
        self.toast(&format!("Undone: {label}"));
    }
}

pub(super) fn wire(app: &Rc<App>, ui: &Dash) {
    let a = app.clone();
    ui.on_undo(move || a.undo());
}
