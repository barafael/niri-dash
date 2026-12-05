//! A factory floor planner on niri-dash's board: machines of a closed set of kinds, with
//! footprints that aren't rectangles, placed on a hall's floor, turned, pinned and laid out by
//! how much material goes between them.
//!
//! It is a second app on `niri-dash-board`, there to see how much of the dashboard holds for
//! tiles that aren't widgets. The board does the placing ([`niri_dash_board::Board`]), the
//! layout ([`niri_dash_board::autolayout`]) and the keyboard's labels and moves
//! ([`niri_dash_board::nav`]); this crate brings the machines ([`machines`]), a window, and a
//! file to keep the floor in ([`floor`]).

slint::include_modules!();

pub mod app;
pub mod floor;
pub mod headless;
pub mod machines;

/// Running the planner failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("setting up Slint's platform: {0}")]
    Platform(#[from] slint::platform::SetPlatformError),
    #[error("the window: {0}")]
    Ui(#[from] slint::PlatformError),
    #[error("writing the PNG: {0}")]
    Png(#[from] png::EncodingError),
    #[error(transparent)]
    Floor(#[from] floor::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
