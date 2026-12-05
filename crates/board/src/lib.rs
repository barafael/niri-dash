//! The dashboard without its tiles: a grid of tiles that are placed, moved, resized, pinned and
//! laid out by themselves ([`board`], [`autolayout`]), and walked with the keyboard ([`nav`]).
//!
//! An app brings the tiles: a closed set of kinds, known when it is built, as a type that
//! implements [`Tile`]. niri-dash's are its widgets; a floor planner's are its machines, whose
//! footprints aren't rectangles ([`Footprint::Fixed`]) and turn ([`Turn`]).
//!
//! Nothing here draws. The app's UI shows [`Placed`] tiles where the board says, and asks the
//! board before it moves one.

pub mod autolayout;
pub mod board;
pub mod geom;
pub mod nav;
pub mod tile;

#[cfg(test)]
mod testing;

pub use board::{Board, Placed, Refit, Reflow, Snapshot};
pub use geom::{Cells, Mask, Rect, Shape, Turn};
pub use tile::{Footprint, KindInfo, Tile, check_kinds};

/// The size of a round tile that doesn't give one.
pub const ROUND_SIZE: i32 = 2;

/// The largest round tile [`autolayout`] makes.
pub const ROUND_MAX: i32 = 3;
