//! Where niri-dash keeps its files (the XDG directories, or one directory of its own for tests),
//! and reading and writing them: on disk, or in a browser in the page's localStorage, where the
//! same paths are the keys.

use std::path::PathBuf;

/// `$NIRI_DASH_HOME/<sub>` if that is set: one directory for everything niri-dash keeps, so tests
/// and the stress run stay off the real files.
fn under_home(sub: &str) -> Option<PathBuf> {
    crate::env::Var::Home
        .get()
        .map(|home| PathBuf::from(home).join(sub))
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

#[cfg(not(target_arch = "wasm32"))]
pub use disk::*;
#[cfg(target_arch = "wasm32")]
pub use page::*;

/// The files themselves.
#[cfg(not(target_arch = "wasm32"))]
mod disk {
    use std::path::{Path, PathBuf};

    /// The text of the file at `path`, if there is one.
    pub fn read(path: &Path) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    /// Write `path` through a temporary file next to it, so a crash halfway doesn't leave half a
    /// file. Makes the directory if needed. A symlink (a dotfile kept elsewhere) is written
    /// where it points: renaming over the link itself would replace it with a plain file.
    pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
        let target = std::fs::canonicalize(path).ok();
        let path = target.as_deref().unwrap_or(path);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    }

    /// The files in a directory; none if it can't be read.
    pub fn list(dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|rd| rd.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    }
}

/// A browser has no files: the page keeps them in its localStorage, a path as the key.
#[cfg(target_arch = "wasm32")]
mod page {
    use std::{
        io::{Error, ErrorKind},
        path::{Path, PathBuf},
    };
    use web_sys::Storage;

    const PREFIX: &str = "niri-dash:";

    /// Absent or refused in some private windows: then nothing is kept, and that is all.
    fn storage() -> Option<Storage> {
        web_sys::window().and_then(|w| w.local_storage().ok().flatten())
    }

    fn key(path: &Path) -> String {
        format!("{PREFIX}{}", path.display())
    }

    pub fn read(path: &Path) -> Option<String> {
        storage()?.get_item(&key(path)).ok().flatten()
    }

    /// A write to localStorage is whole or doesn't happen.
    pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
        storage()
            .ok_or_else(|| Error::new(ErrorKind::Unsupported, "no localStorage"))?
            .set_item(&key(path), text)
            .map_err(|_| Error::new(ErrorKind::StorageFull, "localStorage is full"))
    }

    /// The files in a directory.
    pub fn list(dir: &Path) -> Vec<PathBuf> {
        let Some(storage) = storage() else {
            return Vec::new();
        };
        let wanted = format!("{}/", key(dir));
        (0..storage.length().unwrap_or(0))
            .filter_map(|i| storage.key(i).ok().flatten())
            .filter_map(|k| k.strip_prefix(&wanted).map(str::to_string))
            .filter(|name| !name.contains('/'))
            .map(|name| dir.join(name))
            .collect()
    }

    /// Everything the page keeps: for starting over.
    pub fn clear() {
        let Some(storage) = storage() else {
            return;
        };
        let keys: Vec<String> = (0..storage.length().unwrap_or(0))
            .filter_map(|i| storage.key(i).ok().flatten())
            .filter(|k| k.starts_with(PREFIX))
            .collect();
        for k in keys {
            let _ = storage.remove_item(&k);
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    /// A symlinked dotfile stays a link: what is written lands in the file it points to.
    #[test]
    fn writing_a_symlinked_file_keeps_the_link() {
        let dir = std::env::temp_dir().join(format!("niri-dash-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dotfiles")).unwrap();
        let real = dir.join("dotfiles/config.kdl");
        let link = dir.join("config.kdl");
        std::fs::write(&real, "old").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        super::write(&link, "new").unwrap();
        assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "new");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
