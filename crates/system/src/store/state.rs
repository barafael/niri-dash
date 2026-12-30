//! state.json: what niri-dash keeps across restarts that isn't the user's to write (do not
//! disturb, the timer, picked colors, night light, the widget picker's filter). config.kdl stays
//! the user's hand-written file and isn't touched for these.

use serde::{Deserialize, Serialize};

/// The newest format of state.json this niri-dash reads, and the one it writes.
pub const STATE_VERSION: u32 = 1;

/// state.json as it is on disk: the format's version, then the state. A file without a version is
/// version 1 (the release candidates wrote none).
#[derive(Serialize, Deserialize)]
pub(super) struct OnDisk<S> {
    #[serde(default = "first")]
    pub version: u32,
    #[serde(flatten)]
    pub state: S,
}

fn first() -> u32 {
    1
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Do not disturb: off when absent, until this time (Unix seconds), or `i64::MAX` for
    /// "until turned off".
    pub dnd_until: Option<i64>,
    /// A running timer's end (Unix milliseconds) and its full length in seconds.
    pub timer_end: Option<i64>,
    pub timer_secs: u32,
    /// Picked colors as "#rrggbb", newest first.
    pub colors: Vec<String>,
    pub night_light: NightLight,
    pub pomodoro: Pomodoro,
    /// The widget picker's categories that are filtered out, by name ("Media").
    pub palette_hidden: Vec<String>,
}

/// A change to state.json: one thing it keeps, as it is now.
#[derive(Debug, Clone, PartialEq)]
pub enum StateOp {
    /// Do not disturb: see [`State::dnd_until`].
    Dnd(Option<i64>),

    /// The timer: when it ends if it runs (Unix milliseconds), and its length in seconds.
    Timer {
        end: Option<i64>,
        secs: u32,
    },

    /// The picked colors, newest first.
    Colors(Vec<String>),

    NightLight(NightLight),

    Pomodoro(Pomodoro),

    /// The widget picker's categories that are filtered out.
    PaletteHidden(Vec<String>),
}

impl State {
    /// Make the change; whether it changed anything.
    pub fn apply(&mut self, op: StateOp) -> bool {
        fn set<T: PartialEq>(field: &mut T, value: T) -> bool {
            let changed = *field != value;
            *field = value;
            changed
        }
        match op {
            StateOp::Dnd(until) => set(&mut self.dnd_until, until),
            StateOp::Timer { end, secs } => {
                set(&mut self.timer_end, end) | set(&mut self.timer_secs, secs)
            }
            StateOp::Colors(colors) => set(&mut self.colors, colors),
            StateOp::NightLight(n) => set(&mut self.night_light, n),
            StateOp::Pomodoro(p) => set(&mut self.pomodoro, p),
            StateOp::PaletteHidden(hidden) => set(&mut self.palette_hidden, hidden),
        }
    }
}

/// Where the pomodoro stood: its part (0 focus, 1 short break, 2 long break), how many focus
/// sessions of the round are done, and the end of the part if it was running.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pomodoro {
    pub phase: u8,
    pub done: u32,
    /// Unix milliseconds.
    pub end: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NightLight {
    pub on: bool,
    /// The temperature when on, in kelvin.
    pub kelvin: u32,
}

impl Default for NightLight {
    fn default() -> Self {
        Self {
            on: false,
            kelvin: 4500,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_missing_fields() {
        let s = State {
            dnd_until: Some(42),
            colors: vec!["#112233".into()],
            ..Default::default()
        };
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<State>(&text).unwrap(), s);
        // Files with fields missing, or ones it doesn't know, still load.
        let s: State = serde_json::from_str(r#"{"timer_secs":60,"other":1}"#).unwrap();
        assert_eq!(s.timer_secs, 60);
        assert_eq!(s.dnd_until, None);
        assert_eq!(s.night_light.kelvin, 4500);
    }

    #[test]
    fn a_change_says_whether_it_changed_anything() {
        let mut s = State::default();
        assert!(s.apply(StateOp::Dnd(Some(7))));
        assert!(!s.apply(StateOp::Dnd(Some(7))), "the same again");
        assert!(s.apply(StateOp::Timer {
            end: None,
            secs: 300
        }));
        assert_eq!((s.dnd_until, s.timer_secs), (Some(7), 300));
    }
}
