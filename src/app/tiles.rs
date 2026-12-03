//! The app's side of the dashboard's hooks: what a kind of widget does when the dashboard tells
//! it something.

use super::App;
use crate::tiles::Kind;
use niri_dash_system::{Tell, weather};

impl App {
    /// The settings of a `kind` widget changed in edit mode (the dashboard has saved them).
    pub(super) fn tile_settings_changed(&self, kind: Kind) {
        if kind == Kind::Weather {
            let config = crate::tiles::weather_config(&self.layout.borrow(), self.locale.us);
            self.tx.tell(weather::Command::Configure(config));
        }
    }
}
