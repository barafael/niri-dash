//! `floor-planner [FLOOR.kdl] [--picture OUT.png] [--keys KEYS]`
//!
//! Opens the floor in FLOOR.kdl (a demo hall if there is none, written there on the first
//! change). `--picture` draws the floor into a PNG instead of opening a window, after typing
//! KEYS (each character one key press, as in the window: `f`, then a label, then `r` turns it).

use floor_planner::{Error, Planner, app::App, floor, headless};
use slint::ComponentHandle;
use std::path::PathBuf;

fn main() -> Result<(), Error> {
    let mut file = None;
    let mut picture = None;
    let mut keys = String::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--picture" => picture = args.next().map(PathBuf::from),
            "--keys" => keys = args.next().unwrap_or_default(),
            _ => file = Some(PathBuf::from(arg)),
        }
    }
    let board = match &file {
        Some(path) if path.exists() => floor::read(path)?,
        _ => floor::demo(),
    };
    let window = picture
        .as_ref()
        .map(|_| headless::install(1400, 860))
        .transpose()?;
    let ui = Planner::new()?;
    let app = App::new(&ui, board, file);
    for c in keys.chars() {
        app.key(&c.to_string());
    }
    match (picture, window) {
        (Some(path), Some(window)) => {
            ui.show()?;
            headless::picture(&window, &path)?;
        }
        _ => ui.run()?,
    }
    Ok(())
}
