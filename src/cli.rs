//! The command line: parsing it, and handing what it asks for to a running dashboard over its
//! control socket, or becoming the dashboard if there is none.

use crate::{Control, app, desktop, mascots};

mod say;
use clap::{Parser, Subcommand};
use say::say;
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the command line reports when a command fails.
#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("sending command: {0}")]
    Send(#[source] std::io::Error),
    #[error("niri-dash is not running: {0}")]
    NotRunning(#[source] std::io::Error),
    #[error("niri-dash is not running")]
    NobodyListening,
    #[error("reading stdin: {0}")]
    Stdin(#[source] std::io::Error),
    #[error("nothing to say")]
    NothingToSay,
    #[error("{0}")]
    BadTarget(String),
    #[error("night-light takes toggle, on, off or a temperature in kelvin, not {0:?}")]
    BadNightLight(String),
    #[error(transparent)]
    App(#[from] app::Error),
    #[error(transparent)]
    Desktop(#[from] desktop::Error),
}

/// The part of `niri-dash --help` for Plasma users.
const PLASMA_HELP: &str = "\
On KDE Plasma (6):
  Start it at login: `niri-dash autostart` (or System Settings > Autostart > Add New > Login
  Script, and pick the niri-dash binary).
  Bind a key to `niri-dash toggle`: System Settings > Keyboard > Shortcuts > Add New >
  Command or Script.

  Plasma keeps showing the notifications; the notification widget's bell and `niri-dash dnd`
  pause Plasma's pop-ups. Night light is KWin's: the switch and `niri-dash night-light` pause
  or resume its schedule while niri-dash runs; its times and warmth are set in System Settings.
  Keyboard layouts, the color picker, Log out and going to a Claude session's window (and, in
  Konsole, its tab) go through Plasma. The window list needs `niri-dash desktop-entries` run once
  (KWin gives it only to programs whose desktop file asks), and then niri-dash restarted.
  Not available on Plasma: noticing screen sharing. `niri-dash window-rules` writes rules for
  niri only.";

#[derive(Parser)]
#[command(
    version,
    about = "A fullscreen widget dashboard for niri (and KDE Plasma)",
    after_long_help = PLASMA_HELP
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Clone)]
enum Command {
    /// Run the dashboard in the background (the default). Put this in niri's spawn-at-startup (or
    /// Plasma's Autostart).
    Daemon {
        /// Show the dashboard right away.
        #[arg(long)]
        show: bool,
    },
    #[command(flatten)]
    Control(Control),
    /// Run one widget as a standalone app in its own window, e.g. `niri-dash app clock`. If it is
    /// already running, show and focus it.
    App {
        /// The widget, as named in config.kdl.
        #[arg(value_enum)]
        widget: crate::tiles::Kind,
        /// Close it if it is open, show it otherwise (for keybinds).
        #[arg(long, conflicts_with = "quit")]
        toggle: bool,
        /// Stop it, also if it keeps running in the background (clipboard).
        #[arg(long)]
        quit: bool,
    },
    /// Make a mascot widget say something, e.g. `niri-dash say --to zolli "Build finished"`. The
    /// line waits in its speech bubble until clicked away or it expires; meanwhile the mascot's
    /// own remarks pause.
    Say {
        /// What to say; `-` reads it from standard input.
        #[arg(required = true)]
        text: Vec<String>,
        /// schraubi, zolli, verschnitti, cow, all, or any (one of them; the default).
        #[arg(short, long)]
        to: Option<String>,
        /// What it wears: helmet for a warning, vest for something to be careful about, beard
        /// for musing; shades, tophat and party just for fun.
        #[arg(short, long, value_enum)]
        outfit: Option<mascots::Outfit>,
        /// Seconds the line stays up [default: 900]; 0 keeps it until clicked.
        #[arg(long = "for", value_name = "SECS")]
        secs: Option<u64>,
        /// Also open the dashboard.
        #[arg(long)]
        show: bool,
    },
    /// Make the screen warmer for the evening: `niri-dash night-light` toggles it, `on`/`off`
    /// switch it, a temperature like `4000` (in kelvin, 1000–6500) turns it on at that warmth.
    NightLight {
        #[arg(default_value = "toggle")]
        value: String,
    },
    /// Print niri window rules for the standalone apps (floating, focused, the center third of the
    /// screen), as a file to `include` from niri's config. For niri only: Plasma has its window
    /// rules in System Settings.
    WindowRules {
        /// Write them to this file instead of printing them.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Install desktop entries ("Clock (niri-dash)", …) that launch the standalone apps, into
    /// ~/.local/share/applications. On KDE Plasma they also give niri-dash the window list: run
    /// this once, then restart niri-dash.
    DesktopEntries {
        /// Remove them instead.
        #[arg(long)]
        remove: bool,
    },
    /// Start the daemon at login: write niri-dash.desktop into ~/.config/autostart, which KDE
    /// Plasma reads. On niri, use spawn-at-startup instead.
    Autostart {
        /// Stop starting it at login instead.
        #[arg(long)]
        remove: bool,
    },
    /// Render the dashboard offscreen to a PNG (for development).
    #[command(hide = true)]
    Snapshot(app::snapshot::Args),
    /// Press random keys at the dashboard, on made-up data, and check what they do (for
    /// development). Changes nothing on the system: its files go to a temporary directory.
    #[command(hide = true)]
    Stress(app::stress::Args),
}

pub fn socket_path() -> PathBuf {
    named_socket_path("")
}

/// The control socket of a standalone app (`suffix` = its widget name), or the dashboard's ("").
pub fn named_socket_path(suffix: &str) -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    // The display may be its socket's full path (`/run/user/1000/wayland-1`): its name is
    // what tells displays apart, and slashes would make the socket's a path to nowhere.
    let display = Path::new(&display)
        .file_name()
        .map_or_else(|| display.clone(), |n| n.to_string_lossy().into_owned());
    let suffix = if suffix.is_empty() {
        String::new()
    } else {
        format!("-{suffix}")
    };
    dir.join(format!("niri-dash-{display}{suffix}.sock"))
}

/// How long `quit` waits for the instance to be gone.
const QUIT_PATIENCE: Duration = Duration::from_secs(10);

/// Write `line` to the control socket at `path`: `Error::NotRunning` if nothing listens there.
/// A quit returns once the instance has exited, so one started right after doesn't find it still
/// listening.
fn send(path: &Path, line: &str) -> Result<(), Error> {
    let mut s = UnixStream::connect(path).map_err(Error::NotRunning)?;
    writeln!(s, "{line}").map_err(Error::Send)?;
    if line == Control::Quit.as_ref() {
        gone(s);
    }
    Ok(())
}

/// Until the instance told to quit on `s` has exited: it keeps the connection open, so it
/// closes as the process ends. (One from before 1.0 closes it right away.)
fn gone(mut s: UnixStream) {
    let _ = s.shutdown(Shutdown::Write);
    let _ = s.set_read_timeout(Some(QUIT_PATIENCE));
    if let Err(e) = s.read_to_end(&mut Vec::new()) {
        log::warn!(
            "niri-dash was told to quit and is still running after {} s ({e})",
            QUIT_PATIENCE.as_secs()
        );
    }
}

/// `niri-dash app <widget>`: hand the request to a running instance, or become it.
fn app_client(kind: crate::tiles::Kind, toggle: bool, quit: bool) -> Result<(), Error> {
    let control = if quit {
        Control::Quit
    } else if toggle {
        Control::Toggle
    } else {
        Control::Show
    };
    match send(&named_socket_path(kind.name()), control.as_ref()) {
        Err(Error::NotRunning(_)) if quit => Ok(()),
        Err(Error::NotRunning(_)) => Ok(app::run_app(kind)?),
        sent => sent,
    }
}

/// Send `control` to the dashboard.
fn client(control: Control) -> Result<(), Error> {
    match send(&socket_path(), control.as_ref()) {
        Err(Error::NotRunning(_))
            if matches!(control, Control::Toggle | Control::Show | Control::Edit) =>
        {
            // Not running yet: become the daemon, showing (or editing) right away.
            let first = if control == Control::Toggle {
                Control::Show
            } else {
                control
            };
            Ok(app::run(Some(first))?)
        }
        Err(Error::NotRunning(_)) if matches!(control, Control::Hide | Control::Quit) => Ok(()),
        sent => sent,
    }
}

/// The command line: parse it, run the command, and report how it went.
pub fn main() -> std::process::ExitCode {
    crate::started();
    let result = run();
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("niri-dash: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Error> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,zbus=warn,system_tray=warn"),
    )
    .init();
    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Daemon { show: false }) {
        Command::Daemon { show } => Ok(app::run(show.then_some(Control::Show))?),
        Command::App {
            widget,
            toggle,
            quit,
        } => app_client(widget, toggle, quit),
        Command::Say {
            text,
            to,
            outfit,
            secs,
            show,
        } => say(text, to, outfit, secs, show),
        Command::DesktopEntries { remove } => Ok(desktop::entries(remove)?),
        Command::Autostart { remove } => Ok(desktop::autostart(remove)?),
        Command::WindowRules { output } => Ok(desktop::window_rules(output.as_deref())?),
        Command::Snapshot(args) => Ok(app::snapshot::run(&args, args.app)?),
        Command::Stress(args) => Ok(app::stress::run(&args)?),
        Command::NightLight { value } => {
            let cmd = niri_dash_system::night_light::Cmd::parse(&value)
                .ok_or(Error::BadNightLight(value))?;
            send(&socket_path(), &cmd.to_wire())
        }
        Command::Control(control) => client(control),
    }
}
