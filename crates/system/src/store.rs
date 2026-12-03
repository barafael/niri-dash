//! The files niri-dash keeps: config.kdl, which the user writes too, and state.json, which only
//! niri-dash does.

pub mod doc;
mod file;
mod state;

pub use file::ConfigFile;
use kdl::KdlValue;
pub use state::{NightLight, Pomodoro, State, StateOp};
use strum::{AsRefStr, EnumString};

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
