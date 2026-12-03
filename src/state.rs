//! Runtime state the daemon keeps across restarts: do not disturb, the timer, the picked
//! colors, night light and the widget picker's filter. It lives in
//! `~/.local/state/niri-dash/state.json`; config.kdl stays the user's hand-written file and isn't
//! touched for these.

pub use niri_dash_system::store::{NightLight, Pomodoro, State};
use std::path::PathBuf;

pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("NIRI_DASH_STATE") {
        return PathBuf::from(p);
    }
    crate::files::state_home().join("niri-dash/state.json")
}

pub fn load() -> State {
    let path = path();
    match crate::files::read(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            log::warn!("{}: {e}; starting fresh", path.display());
            State::default()
        }),
        Err(_) => State::default(),
    }
}

pub fn save(state: &State) {
    let path = path();
    let json = serde_json::to_vec_pretty(state).expect("the state serializes");
    crate::files::write_later(path, json);
}
