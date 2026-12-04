//! The environment variables niri-dash reads at run time, and the one it sets, all in one place.
//! The manual lists those meant for its users (book/src/reference/environment.md); the rest are
//! for its tests.

use std::ffi::OsString;
use strum::{Display, EnumIter, IntoStaticStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, EnumIter, IntoStaticStr)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE", prefix = "NIRI_DASH_")]
pub enum Var {
    /// The path of config.kdl, instead of the one in the configuration directory.
    Config,

    /// The path of state.json, instead of the one in the state directory.
    State,

    /// One directory for everything niri-dash keeps, in place of the XDG ones.
    Home,

    /// `auto`, `gpu` or `software`, over the config's `renderer`.
    Renderer,

    /// Runs on the web version's simulated machine.
    Sim,

    /// Runs on the mock system's made-up data.
    Mock,

    /// Shows the dashboard without grabbing the keyboard.
    NoKeyboard,

    /// `0` keeps the dashboard off the accessibility bus.
    Atspi,

    /// Set, not read: the mascot's name, in the environment of its command.
    Mascot,

    /// Says a test runs under a private session bus of its own, so it may publish on it.
    PrivateBus,

    /// Lets an ignored test move the focus around in a throwaway KWin.
    TestKwin,

    /// Lets an ignored test switch the tabs of a throwaway Konsole.
    TestKonsole,
}

impl Var {
    /// Its name, `NIRI_DASH_…`.
    pub fn name(self) -> &'static str {
        self.into()
    }

    /// Its value, if it is set.
    pub fn get(self) -> Option<OsString> {
        std::env::var_os(self.name())
    }

    /// Its value, if it is set and is text.
    pub fn text(self) -> Option<String> {
        std::env::var(self.name()).ok()
    }

    pub fn is_set(self) -> bool {
        self.get().is_some()
    }

    /// Whether the manual lists it: the ones for niri-dash's users, not its tests'.
    pub fn for_users(self) -> bool {
        !matches!(self, Self::PrivateBus | Self::TestKwin | Self::TestKonsole)
    }
}
