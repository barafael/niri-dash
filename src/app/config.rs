//! config.kdl: telling the store what changed, and taking it back when someone else changed it.

use super::App;
use niri_dash_system::{
    Command, Tell,
    store::{self, Config},
    weather,
};

impl App {
    /// Tell the store what changed in the layout. What a full queue refuses is told with the
    /// next change.
    pub(super) fn save_layout(&self) {
        let mut layout = self.layout.borrow_mut();
        if let Some(cmd) = layout.tell()
            && self.tx.send(Command::Store(cmd)).is_ok()
        {
            layout.mark_told();
        }
    }

    pub(super) fn apply_settings(&self) {
        let weather = crate::tiles::weather_config(&self.layout.borrow(), self.locale.us);
        self.apply_look(self.visible.get());
        self.tx.tell(weather::Command::Configure(weather));
        self.apply_grid();
    }

    /// What the store says about config.kdl.
    pub(super) fn config_event(&self, ev: store::Event) {
        match ev {
            store::Event::Config(config) => self.reload_config(&config),
            store::Event::Broken(e) => self.toast(&format!("config.kdl: {e}")),
            store::Event::ThemeFiles => self.apply_look(self.visible.get()),
        }
    }

    /// config.kdl as someone else changed it: the layout is that now.
    fn reload_config(&self, config: &Config) {
        let (refit, warnings) = self.layout.borrow_mut().reload(config);
        self.forget_history();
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
}
