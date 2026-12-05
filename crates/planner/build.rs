//! Compiles the planner's UI. `@dash` is niri-dash's own ui/ directory: the planner takes its
//! theme and buttons from there, as an app on a split-out dashboard library would.

use std::{collections::HashMap, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let dash = manifest.join("../../ui");
    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(HashMap::from([("dash".to_string(), dash)]));
    slint_build::compile_with_config("ui/planner.slint", config).expect("slint build failed");
}
