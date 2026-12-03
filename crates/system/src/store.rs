//! The files niri-dash keeps: config.kdl, which the user writes too, and state.json, which only
//! niri-dash does.

pub mod doc;
mod state;

pub use state::{NightLight, Pomodoro, State};
use strum::{AsRefStr, EnumString};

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
