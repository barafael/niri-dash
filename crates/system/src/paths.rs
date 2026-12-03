//! Where niri-dash keeps its files: the XDG directories, or one directory of its own for tests
//! (`$NIRI_DASH_HOME`). In a browser there are no directories; the paths are only names there.

use std::path::PathBuf;

/// `$NIRI_DASH_HOME/<sub>` if that is set: one directory for everything niri-dash keeps, so tests
/// and the stress run stay off the real files.
fn under_home(sub: &str) -> Option<PathBuf> {
    std::env::var_os("NIRI_DASH_HOME").map(|home| PathBuf::from(home).join(sub))
}

/// A directory from `dirs`, or the current directory where there is none (no home directory).
fn or_here(dir: Option<PathBuf>) -> PathBuf {
    dir.unwrap_or_else(|| PathBuf::from("."))
}

/// `$XDG_CONFIG_HOME`, usually `~/.config`.
pub fn config_home() -> PathBuf {
    under_home("config").unwrap_or_else(|| or_here(dirs::config_dir()))
}

/// `$XDG_DATA_HOME`, usually `~/.local/share`.
pub fn data_home() -> PathBuf {
    under_home("data").unwrap_or_else(|| or_here(dirs::data_dir()))
}

/// `$XDG_STATE_HOME`, usually `~/.local/state`; the data directory where there is no such
/// directory.
pub fn state_home() -> PathBuf {
    under_home("state").unwrap_or_else(|| or_here(dirs::state_dir().or_else(dirs::data_dir)))
}

/// Write `path` through a temporary file next to it, so a crash halfway doesn't leave half a
/// file. Makes the directory if needed.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_atomic(path: &std::path::Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)
}
