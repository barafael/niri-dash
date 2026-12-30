//! The files niri-dash keeps: config.kdl, which the user writes too, and state.json, which only
//! niri-dash does. An actor owns both ([`Command`], [`Event`]): the dashboard tells it what
//! changed, as [`Op`]s and [`StateOp`]s, and it writes them out a moment later, all at once. It
//! also watches config.kdl, and the theme's files: when someone else changes config.kdl, that
//! version wins, and the dashboard is told so ([`Event::Config`]). One that is told nothing more
//! ends, once it has written what it has.
//!
//! [`open`] reads both files before the dashboard starts, so it starts from what the store has.

#[cfg(not(target_arch = "wasm32"))]
mod actor;
mod core;
pub mod doc;
mod file;
mod state;
#[cfg(target_arch = "wasm32")]
mod web;

use crate::env::Var;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use actor::Store;
pub use core::Core;
pub use doc::CONFIG_VERSION;
pub use file::ConfigFile;
use kdl::KdlValue;
pub use state::{NightLight, Pomodoro, STATE_VERSION, State, StateOp};
use std::path::PathBuf;
use strum::{AsRefStr, EnumString};

/// What the dashboard asks of the store.
#[derive(Debug)]
pub enum Command {
    /// Changes to config.kdl, made on the version of it `rev` is. Dropped if the file was read
    /// again since (the dashboard is told then, and starts over from it).
    Config { rev: Rev, ops: Vec<Op> },

    /// A change to state.json.
    State(StateOp),

    /// Watch these files (the color scheme and style in use) and say when one changes. The newest
    /// list counts.
    Watch(Vec<PathBuf>),
}

/// What the store tells the dashboard.
#[derive(Debug)]
pub enum Event {
    /// config.kdl was changed by someone else, and is this now.
    Config(Box<Config>),

    /// config.kdl was changed by someone else and doesn't parse: changes aren't written over it
    /// until it does.
    Broken(SyntaxError),

    /// A file of the theme in use changed.
    ThemeFiles,
}

/// Which version of config.kdl: a new one each time someone else changes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rev(u32);

/// config.kdl as the store has it, for the dashboard to lay out.
#[derive(Debug, Clone)]
pub struct Config {
    /// What the dashboard's changes are made on ([`Command::Config`]).
    pub rev: Rev,

    pub file: ConfigFile,
}

/// config.kdl isn't KDL: where, and what is wrong.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{}{message}", line.map(|l| format!("line {l}: ")).unwrap_or_default())]
pub struct SyntaxError {
    pub line: Option<usize>,

    pub message: String,
}

/// Where the files are.
#[derive(Debug, Clone)]
pub struct Paths {
    pub config: PathBuf,

    pub state: PathBuf,
}

impl Paths {
    /// `~/.config/niri-dash/config.kdl` and `~/.local/state/niri-dash/state.json`, or what
    /// `$NIRI_DASH_CONFIG` and `$NIRI_DASH_STATE` say (for development: a scratch copy).
    pub fn from_env() -> Self {
        let var = |v: Var| v.get().map(PathBuf::from);
        Self {
            config: var(Var::Config)
                .unwrap_or_else(|| crate::paths::config_home().join("niri-dash/config.kdl")),
            state: var(Var::State)
                .unwrap_or_else(|| crate::paths::state_home().join("niri-dash/state.json")),
        }
    }
}

/// What the files held when the store opened them: what the dashboard starts from.
#[derive(Debug, Clone)]
pub struct Saved {
    /// config.kdl, or why it doesn't parse.
    pub config: Result<Config, SyntaxError>,

    pub state: State,
}

/// A store that has read its files and is ready to start: hand it to the system.
#[derive(Debug)]
pub struct Opened {
    pub(crate) core: Core,

    pub(crate) paths: Paths,
}

/// Run the store `opened` on the current runtime, reporting to `events`: where to send it
/// commands, and its task, which ends (with everything written) once the sender is gone. Without
/// one, what is sent goes nowhere.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn spawn(
    opened: Option<Opened>,
    events: crate::Sink<crate::Event>,
) -> (
    crate::Sender<Command>,
    Option<tokio::task::JoinHandle<Store>>,
) {
    let (tx, rx) = crate::channel(crate::COMMAND_QUEUE);
    let task = opened.map(|opened| tokio::spawn(Store::new(opened, events).event_loop(rx)));
    (tx, task)
}

/// Run the store `opened` on the page's event loop, reporting to `events`: where to send it
/// commands. Without one, what is sent goes nowhere.
#[cfg(target_arch = "wasm32")]
pub(crate) fn spawn(
    opened: Option<Opened>,
    events: crate::Sink<crate::Event>,
) -> crate::Sender<Command> {
    let (tx, rx) = crate::channel(crate::COMMAND_QUEUE);
    if let Some(opened) = opened {
        wasm_bindgen_futures::spawn_local(web::run(opened, events, rx));
    }
    tx
}

/// Read both files (`default` stands in for a config.kdl that isn't there, and is written once the
/// store runs). For the dashboard to start from, and the store to start with.
pub fn open(paths: Paths, default: &str) -> (Opened, Saved) {
    let read = crate::paths::read;
    let (core, saved) = Core::open(read(&paths.config), read(&paths.state), default);
    (Opened { core, paths }, saved)
}

/// A node of config.kdl's `layout` block, the same for as long as the node is there: what
/// [`Op`]s name a widget by. The dashboard gives the widgets it adds ids of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(pub u32);

/// What config.kdl says about a widget.
#[derive(Debug, Clone, PartialEq)]
pub struct Widget {
    /// Its kind's name in config.kdl (`clock`).
    pub name: String,

    pub at: Rect,

    pub shape: Shape,

    /// The shape its kind has without a `shape` property: a widget of another shape says so.
    pub default_shape: Shape,

    pub pinned: bool,

    /// Its settings, only those that differ from the default.
    pub settings: Vec<(String, KdlValue)>,
}

/// A change to config.kdl, made where it belongs and nowhere else: what is around it (comments,
/// spacing, nodes niri-dash doesn't know) stays as it was written.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// A widget comes, before `before` (last without one). One removed before comes back as it
    /// was in the file, comments and all.
    Add {
        id: WidgetId,
        before: Option<WidgetId>,
        widget: Widget,
    },

    Remove(WidgetId),

    /// A widget moved, was resized or changed shape.
    Place {
        id: WidgetId,
        at: Rect,
        shape: Shape,
        default_shape: Shape,
    },

    Pin {
        id: WidgetId,
        pinned: bool,
    },

    /// A widget's settings are these now.
    Settings {
        id: WidgetId,
        values: Vec<(String, KdlValue)>,
    },

    Theme {
        colorscheme: String,
        style: String,
    },

    /// The adjustments on top of the style, the theme node's children.
    StyleOverrides(Vec<(String, KdlValue)>),

    /// An explicit grid of columns and rows, or the automatic one.
    Grid(Option<(i32, i32)>),
}

/// A widget's shape. Round widgets are square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, EnumString, AsRefStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Shape {
    #[default]
    Rect,
    Round,
}

impl Shape {
    /// A size this shape can have: round widgets are square, as big as the larger side.
    pub fn fit(self, w: i32, h: i32) -> (i32, i32) {
        match self {
            Shape::Rect => (w, h),
            Shape::Round => (w.max(h), w.max(h)),
        }
    }
}

/// A widget rectangle in grid cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub col: i32,
    pub row: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.col < o.col + o.w
            && o.col < self.col + self.w
            && self.row < o.row + o.h
            && o.row < self.row + self.h
    }

    /// Whether it lies within a grid of `cols` x `rows` cells.
    pub fn inside(&self, cols: i32, rows: i32) -> bool {
        self.col >= 0 && self.row >= 0 && self.col + self.w <= cols && self.row + self.h <= rows
    }
}
