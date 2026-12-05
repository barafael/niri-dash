//! Which compositor we run under, decided once when the system starts and carried in every
//! source's [`Ctx`], and the actions that depend on it. Each feature that needs the compositor goes
//! through one function here, which picks niri's IPC or KDE Plasma's D-Bus services (or does
//! without).

use crate::Compositor;
use crate::sources::{Ctx, kde, keyboard, niri};
use std::collections::HashMap;
use std::time::Duration;

/// The compositor the environment names, if it names one: niri sets `NIRI_SOCKET` (and its
/// session `XDG_CURRENT_DESKTOP=niri`), a Plasma session `XDG_CURRENT_DESKTOP=KDE` and
/// `KDE_FULL_SESSION`.
pub fn from_env(
    niri_socket: Option<&str>,
    desktop: Option<&str>,
    kde_session: Option<&str>,
) -> Option<Compositor> {
    let set = |v: Option<&str>| v.is_some_and(|v| !v.is_empty());
    let desktop_is = |name: &str| {
        desktop.is_some_and(|d| d.split(':').any(|d| d.trim().eq_ignore_ascii_case(name)))
    };
    if set(niri_socket) || desktop_is("niri") {
        Some(Compositor::Niri)
    } else if desktop_is("KDE") || set(kde_session) {
        Some(Compositor::Kwin)
    } else {
        None
    }
}

fn env_guess() -> Option<Compositor> {
    let var = |k| std::env::var(k).ok();
    from_env(
        var("NIRI_SOCKET").as_deref(),
        var("XDG_CURRENT_DESKTOP").as_deref(),
        var("KDE_FULL_SESSION").as_deref(),
    )
}

/// The compositor as the environment names it, without asking anyone (for the command line).
pub fn guess() -> Compositor {
    env_guess().unwrap_or(Compositor::Other)
}

/// Decide which compositor this is: from the environment, else by whether KWin is on the session
/// bus. Called once when the system starts.
pub fn detect(rt: &tokio::runtime::Handle) -> Compositor {
    let found = env_guess().unwrap_or_else(|| {
        let kwin = rt.block_on(async {
            tokio::time::timeout(Duration::from_millis(500), kde::kwin_running())
                .await
                .unwrap_or(false)
        });
        if kwin {
            Compositor::Kwin
        } else {
            Compositor::Other
        }
    });
    log::info!("compositor: {found:?}");
    found
}

/// What can be asked of one compositor and not of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::Display)]
pub enum Ask {
    #[strum(to_string = "Picking a color")]
    PickColor,

    #[strum(to_string = "Logging out")]
    LogOut,
}

/// Something only one compositor can do was asked of another.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Niri(#[from] niri::Error),
    #[error(transparent)]
    Kde(#[from] kde::Error),
    #[error("{what} not available on {platform}")]
    Unsupported { what: Ask, platform: Compositor },
}

/// Start what the compositor reports by itself: niri's event stream (windows, keyboard layouts,
/// screencasts), or Plasma's keyboard layouts.
pub fn start(ctx: Ctx) {
    match ctx.compositor() {
        Compositor::Niri => niri::start(ctx),
        Compositor::Kwin => kde::start_keyboard(ctx),
        Compositor::Other => {}
    }
}

/// Where the dashboard would appear, for a surface to lay out for before its first frame: told
/// once as the system starts (and then by niri's event stream when it changes). Blocks (niri's
/// socket is synchronous); elsewhere nobody says, and nothing is sent.
pub fn report_output(ctx: &Ctx) {
    if ctx.compositor() == Compositor::Niri {
        ctx.send(crate::host::Event::Output(niri::focused_output()));
    }
}

pub fn switch_layout(ctx: &Ctx, to: keyboard::Switch) {
    match ctx.compositor() {
        Compositor::Niri => niri::switch_layout(ctx, to),
        Compositor::Kwin => kde::switch_layout(ctx, to),
        Compositor::Other => {}
    }
}

// Focusing and closing on KWin goes through the Wayland thread, which holds its window list: the
// system's window actor sends those commands there instead of calling these.
pub fn focus_window(ctx: &Ctx, id: u64) {
    match ctx.compositor() {
        Compositor::Niri => niri::focus(ctx, id),
        Compositor::Kwin => kde::focus_window(ctx, id),
        Compositor::Other => {}
    }
}

/// Focus the window of process `pid`, if it has one.
pub fn focus_pid(ctx: &Ctx, pid: i32) {
    match ctx.compositor() {
        Compositor::Niri => niri::focus_pid(ctx, pid),
        Compositor::Kwin => kde::focus_pid(ctx, pid),
        Compositor::Other => {}
    }
}

pub fn close_window(ctx: &Ctx, id: u64) {
    if ctx.compositor() == Compositor::Niri {
        niri::close(ctx, id);
    }
}

pub fn stop_cast(ctx: &Ctx, session_id: u64) {
    if ctx.compositor() == Compositor::Niri {
        niri::stop_cast(ctx, session_id);
    }
}

/// A window as the compositor lists it with its process.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessWindow {
    pub id: u64,

    /// "" where the compositor doesn't say.
    pub title: String,
}

/// Every window by the pid of its process. Empty where windows aren't known.
pub async fn windows_by_pid(ctx: &Ctx) -> HashMap<i32, ProcessWindow> {
    match ctx.compositor() {
        Compositor::Niri => {
            tokio::task::spawn_blocking(|| match niri::request(niri_ipc::Request::Windows) {
                Ok(niri_ipc::Response::Windows(ws)) => ws
                    .into_iter()
                    .filter_map(|w| {
                        let window = ProcessWindow {
                            id: w.id,
                            title: w.title.unwrap_or_default(),
                        };
                        Some((w.pid?, window))
                    })
                    .collect(),
                _ => HashMap::new(),
            })
            .await
            .unwrap_or_default()
        }
        Compositor::Kwin => {
            // The window list KWin gave us through Wayland, where it did (see
            // `niri-dash desktop-entries`); otherwise ask KWin through a script. Either way no
            // titles: a Konsole window's is the title of its current tab, and the sessions in its
            // other tabs would all go by it.
            if let Some(listed) = ctx.kwin_windows() {
                return listed
                    .into_iter()
                    .map(|(pid, w)| {
                        let window = ProcessWindow {
                            title: String::new(),
                            ..w
                        };
                        (pid, window)
                    })
                    .collect();
            }
            match kde::windows_by_pid(ctx).await {
                Ok(windows) => windows
                    .into_iter()
                    .map(|(pid, id)| {
                        let window = ProcessWindow {
                            id,
                            title: String::new(),
                        };
                        (pid, window)
                    })
                    .collect(),
                Err(e) => {
                    log::warn!("KWin's windows: {e}");
                    HashMap::new()
                }
            }
        }
        Compositor::Other => HashMap::new(),
    }
}

/// Let the user click a pixel anywhere; `None` if they cancelled. Returns once they did.
pub async fn pick_color(ctx: &Ctx) -> Result<Option<[f64; 3]>, Error> {
    match ctx.compositor() {
        Compositor::Niri => Ok(tokio::task::spawn_blocking(niri::pick_color)
            .await
            .map_err(niri::Error::from)??),
        Compositor::Kwin => Ok(kde::pick_color(ctx).await?),
        Compositor::Other => Err(Error::Unsupported {
            what: Ask::PickColor,
            platform: Compositor::Other,
        }),
    }
}

/// Ask to end the session; niri and Plasma both show their own confirmation first.
pub async fn logout(ctx: &Ctx) -> Result<(), Error> {
    match ctx.compositor() {
        Compositor::Niri => Ok(niri::action_async(niri_ipc::Action::Quit {
            skip_confirmation: false,
        })
        .await?),
        Compositor::Kwin => Ok(kde::logout(ctx).await?),
        Compositor::Other => Err(Error::Unsupported {
            what: Ask::LogOut,
            platform: Compositor::Other,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Capabilities;

    #[test]
    fn detection() {
        use Compositor::*;
        assert_eq!(
            from_env(Some("/run/niri.sock"), Some("KDE"), None),
            Some(Niri)
        );
        assert_eq!(from_env(None, Some("niri"), None), Some(Niri));
        assert_eq!(from_env(Some(""), Some("KDE"), None), Some(Kwin));
        assert_eq!(from_env(None, Some("ubuntu:KDE"), None), Some(Kwin));
        assert_eq!(from_env(None, None, Some("true")), Some(Kwin));
        assert_eq!(from_env(None, Some("sway"), None), None);
        assert_eq!(from_env(None, None, None), None);
    }

    #[test]
    fn what_a_platform_lacks_is_said_one_way() {
        use Compositor::*;
        for (platform, name) in [
            (Niri, "niri"),
            (Kwin, "KDE Plasma"),
            (Other, "this desktop"),
        ] {
            let caps = Capabilities::for_compositor(platform, false);
            assert_eq!(caps.unavailable(), format!("not available on {name}"));
        }
        let e = Error::Unsupported {
            what: Ask::LogOut,
            platform: Other,
        };
        assert_eq!(e.to_string(), "Logging out not available on this desktop");
    }
}
