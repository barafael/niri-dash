//! config.kdl: saving edits, and picking up changes made to it (or the theme files) by hand.

use super::App;
use niri_dash_system::{Tell, weather};
#[cfg(not(target_arch = "wasm32"))]
use {
    super::Watched, super::wayland::Input, crate::layout::Layout, niri_dash_system::Sink,
    std::path::PathBuf, std::time::Duration,
};

impl App {
    pub(super) fn save_layout(&self) {
        if self.config_broken.get() {
            self.toast("config.kdl has errors, so edits aren't saved. Fix the file first.");
            return;
        }
        let text = self.layout.borrow_mut().save();
        let mut written = self.written.borrow_mut();
        written.push_back(text);
        if written.len() > 32 {
            written.pop_front();
        }
    }

    pub(super) fn apply_settings(&self) {
        let weather = crate::tiles::weather_config(&self.layout.borrow(), self.locale.us);
        self.apply_look(self.visible.get());
        self.tx.tell(weather::Command::Configure(weather));
        self.apply_grid();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn reload_config(&self) {
        let path = Layout::path();
        let Ok(text) = crate::files::read(&path) else {
            return;
        };
        let ours = {
            let mut written = self.written.borrow_mut();
            let at = written.iter().position(|w| *w == text);
            // The ones before it have landed already.
            if let Some(at) = at {
                written.drain(..at);
            }
            at.is_some()
        };
        if ours {
            // Our own write; only a color scheme or style file may have changed.
            self.apply_look(self.visible.get());
            return;
        }
        match Layout::parse(&text) {
            Ok((fresh, warnings)) => {
                self.config_broken.set(false);
                let refit = self.layout.borrow_mut().replace(fresh);
                self.forget_history();
                *self.written.borrow_mut() = [text].into();
                self.apply_settings();
                self.sync_widgets();
                self.refresh_settings();
                if refit.changed() {
                    self.save_layout();
                }
                let mut messages = Vec::new();
                if !warnings.is_empty() {
                    messages.push(format!("config.kdl: {}", warnings.join("; ")));
                }
                messages.extend(refit.message());
                if !messages.is_empty() {
                    self.toast(&messages.join("  ·  "));
                }
            }
            Err(e) => {
                self.config_broken.set(true);
                self.toast(&format!("config.kdl: {e}"));
            }
        }
    }
}

/// Watch config.kdl and the theme files: inotify on the directories holding them (after following
/// symlinks, so a symlinked dotfile counts as its target). The list of files changes with the
/// theme, which goes through config.kdl, so the watches are re-synced after every event.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn watch_config(paths: Watched, input: Sink<Input>) {
    use notify::{RecursiveMode, Watcher};
    use std::collections::HashSet;
    fn resolve(p: &std::path::Path) -> PathBuf {
        std::fs::canonicalize(p).unwrap_or_else(|_| {
            match (
                p.parent().and_then(|d| std::fs::canonicalize(d).ok()),
                p.file_name(),
            ) {
                (Some(d), Some(n)) => d.join(n),
                _ => p.to_path_buf(),
            }
        })
    }
    std::thread::Builder::new()
        .name("config-watch".into())
        .spawn(move || {
            // notify's thread waits for room: a change is never lost, and a burst only holds it up.
            let (tx, rx) = std::sync::mpsc::sync_channel::<notify::Result<notify::Event>>(64);
            let mut watcher = match notify::recommended_watcher(move |ev| {
                let _ = tx.send(ev);
            }) {
                Ok(w) => w,
                Err(e) => {
                    log::warn!("not watching the config for changes: {e}");
                    return;
                }
            };
            let mut dirs: HashSet<PathBuf> = HashSet::new();
            let mut list: Vec<PathBuf> = Vec::new();
            loop {
                // The newest list counts.
                if let Some(newer) = paths.lock().ok().and_then(|mut p| p.take()) {
                    list = newer;
                }
                let targets: Vec<PathBuf> = list.iter().map(|p| resolve(p)).collect();
                let want: HashSet<PathBuf> = targets
                    .iter()
                    .filter_map(|t| t.parent().map(|d| d.to_path_buf()))
                    .collect();
                for d in dirs.difference(&want) {
                    let _ = watcher.unwatch(d);
                }
                for d in want.difference(&dirs) {
                    if let Err(e) = watcher.watch(d, RecursiveMode::NonRecursive) {
                        log::debug!("watching {}: {e}", d.display());
                    }
                }
                dirs = want;
                let hits = |ev: notify::Result<notify::Event>| {
                    ev.is_ok_and(|e| {
                        !e.kind.is_access() && e.paths.iter().any(|p| targets.contains(p))
                    })
                };
                let Ok(ev) = rx.recv() else { return };
                let mut changed = hits(ev);
                // Editors save in several steps; report the burst once.
                std::thread::sleep(Duration::from_millis(50));
                while let Ok(ev) = rx.try_recv() {
                    changed |= hits(ev);
                }
                if changed {
                    let _ = input.send(Input::ConfigChanged);
                }
            }
        })
        .expect("spawning config watcher");
}
