//! Desktop entries for the standalone apps (`niri-dash app <widget>`), so launchers list them as
//! "Clock (niri-dash)" and so on. The window's app id matches the entry's file name, which is how
//! launchers and niri connect a window to its entry (and how window rules can match it). On KDE
//! Plasma the entries also let niri-dash see the window list: KWin gives that only to programs
//! whose desktop file asks for it.

use crate::tiles::Kind;
use std::path::{Path, PathBuf};
use strum::IntoEnumIterator;

/// What was being done to a file.
#[derive(Debug, Clone, Copy, strum::Display)]
#[strum(serialize_all = "lowercase")]
enum Action {
    Removing,
    Creating,
    Writing,
}

/// A file operation on a desktop entry (or the window rules) failed.
#[derive(Debug, thiserror::Error)]
#[error("{action} {}: {source}", path.display())]
pub struct Error {
    action: Action,
    path: PathBuf,
    #[source]
    source: std::io::Error,
}

impl Error {
    /// `source`, from doing `action` to the file at `path`.
    fn new(action: Action, path: &Path, source: std::io::Error) -> Self {
        Self {
            action,
            path: path.to_path_buf(),
            source,
        }
    }
}

/// Marks entries we wrote, so removing them never touches anything else.
const MARKER: &str = "X-Niri-Dash-App";

/// What KWin hands only to programs whose desktop file asks for it (matched by the program the
/// entry's Exec runs, so every entry we write covers the dashboard too): the window list.
const KWIN_INTERFACES: &str = "org_kde_plasma_window_management";

pub fn app_id(kind: Kind) -> String {
    format!("niri-dash-{}", kind.name())
}

/// The window title and the launcher name.
pub fn name(kind: Kind) -> String {
    format!("{} (niri-dash)", kind.info().title)
}

fn dir() -> PathBuf {
    niri_dash_system::paths::data_home().join("applications")
}

/// How the entries start us: this binary, by its full path. KWin gives the window list to a
/// program whose desktop entry asks for it, matching the entry's `Exec` with the program's own
/// path; a bare `niri-dash` (found on $PATH) doesn't match, so the window list stayed off.
fn exec() -> String {
    let me = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map(|p| p.to_string_lossy().into_owned());
    match me {
        Ok(p) if p.contains(' ') => format!("\"{p}\""),
        Ok(p) => p,
        Err(_) => "niri-dash".into(),
    }
}

/// A widget's desktop entry. Without launch feedback (`StartupNotify=false`): starting an app that
/// is already open only brings it up and exits, so no new window ends the feedback, and KDE would
/// bounce the icon until its timeout. A fresh start takes well under half a second anyway.
fn entry(kind: Kind, exec: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         GenericName={title}\n\
         Comment={comment}\n\
         Exec={exec} app {widget}\n\
         Icon={icon}\n\
         Terminal=false\n\
         StartupNotify=false\n\
         Categories=Utility;\n\
         StartupWMClass={id}\n\
         SingleMainWindow=true\n\
         X-KDE-Wayland-Interfaces={KWIN_INTERFACES}\n\
         {MARKER}=true\n",
        name = name(kind),
        title = kind.info().title,
        comment = kind.info().description,
        widget = kind.name(),
        icon = kind.info().icon,
        id = app_id(kind),
    )
}

/// Remove the entries we wrote earlier; returns how many.
fn remove_ours() -> Result<usize, Error> {
    let Ok(read) = std::fs::read_dir(dir()) else {
        return Ok(0);
    };
    let mut n = 0;
    for e in read.flatten() {
        let path = e.path();
        let ours = path
            .file_name()
            .and_then(|f| f.to_str())
            .is_some_and(|f| f.starts_with("niri-dash-") && f.ends_with(".desktop"))
            && is_ours(&path);
        if ours {
            std::fs::remove_file(&path).map_err(|e| Error::new(Action::Removing, &path, e))?;
            n += 1;
        }
    }
    Ok(n)
}

/// `niri-dash desktop-entries [--remove]`.
pub fn entries(remove: bool) -> Result<(), Error> {
    let removed = remove_ours()?;
    if remove {
        println!("removed {removed} desktop entries from {}", dir().display());
        return Ok(());
    }
    let dir = dir();
    std::fs::create_dir_all(&dir).map_err(|e| Error::new(Action::Creating, &dir, e))?;
    let exec = exec();
    let mut n = 0;
    for kind in Kind::iter().filter(|&k| crate::tiles::listed(k)) {
        let path = dir.join(format!("{}.desktop", app_id(kind)));
        std::fs::write(&path, entry(kind, &exec))
            .map_err(|e| Error::new(Action::Writing, &path, e))?;
        n += 1;
    }
    println!(
        "installed {n} desktop entries into {} (Exec={exec})",
        dir.display()
    );
    Ok(())
}

/// Where the session starts the daemon from at login, as the XDG autostart spec has it: KDE Plasma
/// reads it, niri doesn't (it has `spawn-at-startup`).
fn autostart_path() -> PathBuf {
    niri_dash_system::paths::config_home()
        .join("autostart")
        .join("niri-dash.desktop")
}

/// The login entry: the daemon, by this binary's full path, as the app entries run it.
fn autostart_entry(exec: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=niri-dash\n\
         Comment=The dashboard's daemon, for `niri-dash toggle`\n\
         Exec={exec} daemon\n\
         Icon=preferences-desktop\n\
         Terminal=false\n\
         StartupNotify=false\n\
         {MARKER}=true\n"
    )
}

/// Whether the file at `path` is one we wrote.
fn is_ours(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t.contains(MARKER))
}

/// `niri-dash autostart [--remove]`: start the daemon at login, or stop doing so. A file of that
/// name that we didn't write stays as it is.
pub fn autostart(remove: bool) -> Result<(), Error> {
    let path = autostart_path();
    let theirs = path.exists() && !is_ours(&path);
    if theirs {
        let why = std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "it wasn't written by niri-dash; remove it yourself, or keep it",
        );
        let action = if remove {
            Action::Removing
        } else {
            Action::Writing
        };
        return Err(Error::new(action, &path, why));
    }
    if remove {
        match std::fs::remove_file(&path) {
            Ok(()) => println!(
                "removed {}: niri-dash no longer starts at login",
                path.display()
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!("{} isn't there: nothing to remove", path.display())
            }
            Err(e) => return Err(Error::new(Action::Removing, &path, e)),
        }
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::new(Action::Creating, dir, e))?;
    }
    let exec = exec();
    std::fs::write(&path, autostart_entry(&exec))
        .map_err(|e| Error::new(Action::Writing, &path, e))?;
    println!(
        "wrote {}: niri-dash starts at login (Exec={exec} daemon)",
        path.display()
    );
    if niri_dash_system::guess_compositor() == niri_dash_system::Compositor::Niri {
        eprintln!(
            "niri-dash: niri doesn't read that directory; put `spawn-at-startup \"niri-dash\"` \
             into niri's config instead"
        );
    }
    Ok(())
}

/// The corner radius of the configured theme (style plus config.kdl adjustments), so niri can
/// round the app windows like the dashboard's cards.
fn theme_radius() -> f32 {
    let layout = crate::layout::Layout::read();
    let (look, _) =
        crate::theme::load_look(&layout.colorscheme, &layout.style, &layout.style_overrides);
    look.style.radius
}

/// The recommended niri window rules for the standalone apps, as a file to `include`.
fn window_rules_text() -> String {
    let radius = theme_radius().round() as i32;
    format!(
        r#"// niri window rules for niri-dash's standalone apps (`niri-dash app <widget>`).
// Generated by `niri-dash window-rules`; regenerate it after changing the theme's corner radius.
//
// Use it from ~/.config/niri/config.kdl (niri 25.11 or later):
//
//     include "niri-dash.kdl"
//
// Rules apply in order and later ones win: include this after your own window rules to let these
// take precedence, or before them to override these.

// All apps are quick one-off tools: they float (above the tiled windows), take focus, and open in
// the center third of the screen. Floating windows open centered unless a rule places them.
window-rule {{
    match app-id="^niri-dash-"
    open-floating true
    open-focused true
    default-column-width {{ proportion 0.33333; }}
    default-window-height {{ proportion 0.33333; }}
    geometry-corner-radius {radius}
    clip-to-geometry true
}}

// Clipboard history can hold passwords and other secrets: keep it out of screencasts and
// screenshots (niri's own interactive screenshot UI still shows it).
window-rule {{
    match app-id="^niri-dash-clipboard$"
    block-out-from "screen-capture"
}}

// If you want clipboard history, a key for it, for your binds {{ }} section (niri's default config
// uses Mod+V for toggle-window-floating, so pick one that's free). It starts recording what you
// copy on the first press, and stops with `niri-dash app clipboard --quit`:
//
//     Mod+Ctrl+V {{ spawn "niri-dash" "app" "clipboard" "--toggle"; }}
"#
    )
}

/// `niri-dash window-rules [-o FILE]`.
pub fn window_rules(output: Option<&Path>) -> Result<(), Error> {
    if niri_dash_system::guess_compositor() != niri_dash_system::Compositor::Niri {
        eprintln!(
            "niri-dash: these rules are for niri's config; on KDE Plasma, set up window rules in \
             System Settings (Window Management → Window Rules) matching window class niri-dash-*"
        );
    }
    let text = window_rules_text();
    match output {
        None => print!("{text}"),
        Some(path) => {
            std::fs::write(path, text).map_err(|e| Error::new(Action::Writing, path, e))?;
            eprintln!(
                "wrote {}; add `include \"{}\"` to your niri config",
                path.display(),
                path.display()
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An app that is already open only comes up again: no launch feedback to wait out.
    #[test]
    fn entries_start_the_app_without_launch_feedback() {
        let e = entry(Kind::Clock, "niri-dash");
        assert!(e.contains("\nExec=niri-dash app clock\n"), "{e}");
        assert!(e.contains("\nStartupNotify=false\n"), "{e}");
        assert!(e.contains(&format!("\n{MARKER}=true\n")), "{e}");
    }

    /// The login entry starts the daemon, and is marked as ours so that `--remove` may take it.
    #[test]
    fn the_login_entry_starts_the_daemon() {
        let e = autostart_entry("/usr/bin/niri-dash");
        assert!(e.contains("\nExec=/usr/bin/niri-dash daemon\n"), "{e}");
        assert!(e.contains(&format!("\n{MARKER}=true\n")), "{e}");
    }

    /// KWin matches an entry's `Exec` with the program's path to give it the window list: a bare
    /// name found on $PATH doesn't match.
    #[test]
    fn entries_run_this_binary_by_its_full_path() {
        let exec = exec();
        let path = std::path::Path::new(exec.trim_matches('"'));
        assert!(path.is_absolute(), "{exec}");
        assert_eq!(
            Some(path.to_path_buf()),
            std::env::current_exe()
                .ok()
                .and_then(|p| p.canonicalize().ok())
        );
    }
}
