//! The tiles: what kinds of widget there are, and what each one is. This is the app's side of
//! the dashboard. The dashboard (the grid, edit mode, the keys, the autolayout, the config file)
//! knows a kind only by what is here: its name, its [`KindInfo`], its [`Group`], how much it
//! likes another ([`AFFINITIES`]), whether it works here ([`caveat`]). Naming a kind anywhere
//! else in the dashboard is drawing the line in the wrong place; a test below says where.

use crate::WidgetKind;
use crate::layout::{Layout, WeatherConfig};
use niri_dash_board::{Footprint, Tile};
#[cfg(not(target_arch = "wasm32"))]
use enumflags2::BitFlags;
#[cfg(not(target_arch = "wasm32"))]
use niri_dash_system::Feed;
use niri_dash_system::{Capabilities, Compositor};
use std::str::FromStr;
use strum::{
    AsRefStr, Display, EnumCount, EnumIter, EnumString, IntoEnumIterator, IntoStaticStr,
    VariantArray,
};

/// A widget type. Its name ([`Kind::name`]) is what config.kdl uses, and what the command line
/// takes (`niri-dash app wifi`), so a typo there gets a "similar value" hint from clap.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    EnumIter,
    EnumCount,
    EnumString,
    AsRefStr,
    IntoStaticStr,
    Display,
    VariantArray,
)]
#[cfg_attr(not(target_arch = "wasm32"), derive(clap::ValueEnum))]
#[strum(serialize_all = "kebab-case")]
pub enum Kind {
    Clock,
    Calendar,
    SystemMonitor,
    Windows,
    ClaudeSessions,
    Wifi,
    Bluetooth,
    Battery,
    Volume,
    Brightness,
    Notifications,
    Tray,
    Media,
    Session,
    Clipboard,
    Weather,
    Memory,
    Disks,
    Network,
    Gpu,
    ClaudeUsage,
    Mascot,
    KeyboardLayout,
    ColorPicker,
    Timer,
    Stopwatch,
    Notes,
    Privacy,
    NightLight,
    RemovableDrives,
    Phone,
    AudioDevices,
    SleepTimer,
    Pomodoro,
    About,
    NiriDashInfo,
}

impl Kind {
    /// The name used in config.kdl.
    pub fn name(self) -> &'static str {
        self.into()
    }

    pub fn from_str_opt(name: &str) -> Option<Kind> {
        Kind::from_str(name).ok()
    }

    /// What this kind of widget is: one entry per kind, so a new kind doesn't build until it is
    /// described here.
    pub fn info(self) -> &'static KindInfo {
        use crate::widget_settings::Opt::*;
        match self {
            Kind::Clock => &KindInfo {
                title: "Clock",
                hint: "cl",
                description: "Digital, or analog when round",
                default_size: (4, 2),
                min_size: (2, 1),
                max_size: (6, 3),
                group: Group::Time,
                can_be_round: true,
                starts_round: false,
                settings: &[Hours, Seconds, Date, Zones],
                icon: "preferences-system-time",
                footprint: Footprint::Sized,
            },
            Kind::Calendar => &KindInfo {
                title: "Calendar",
                hint: "ca",
                description: "Month view",
                default_size: (4, 4),
                min_size: (3, 3),
                max_size: (6, 6),
                group: Group::Time,
                can_be_round: true,
                starts_round: false,
                settings: &[FirstDay, WeekNumbers],
                icon: "x-office-calendar",
                footprint: Footprint::Sized,
            },
            Kind::SystemMonitor => &KindInfo {
                title: "System monitor",
                hint: "sm",
                description: "CPU, memory, network, temperature",
                default_size: (4, 3),
                min_size: (2, 2),
                max_size: (6, 5),
                group: Group::System,
                can_be_round: true,
                starts_round: false,
                settings: &[History, Cores],
                icon: "utilities-system-monitor",
                footprint: Footprint::Sized,
            },
            Kind::Windows => &KindInfo {
                title: "Windows",
                hint: "wn",
                description: "Open windows by workspace; click to focus",
                default_size: (5, 5),
                min_size: (3, 2),
                max_size: (8, 8),
                group: Group::Activity,
                can_be_round: false,
                starts_round: false,
                settings: &[],
                icon: "preferences-system-windows",
                footprint: Footprint::Sized,
            },
            Kind::ClaudeSessions => &KindInfo {
                title: "Claude sessions",
                hint: "cs",
                description: "Running Claude Code sessions; click to focus",
                default_size: (4, 3),
                min_size: (3, 2),
                max_size: (6, 5),
                group: Group::Activity,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "utilities-terminal",
                footprint: Footprint::Sized,
            },
            Kind::Wifi => &KindInfo {
                title: "Wi-Fi",
                hint: "wf",
                description: "Networks, connect, radio on/off",
                default_size: (3, 4),
                min_size: (2, 2),
                max_size: (4, 6),
                group: Group::Devices,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "network-wireless",
                footprint: Footprint::Sized,
            },
            Kind::Bluetooth => &KindInfo {
                title: "Bluetooth",
                hint: "bt",
                description: "Devices, connect, adapter on/off",
                default_size: (3, 3),
                min_size: (2, 3),
                max_size: (4, 5),
                group: Group::Devices,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "bluetooth",
                footprint: Footprint::Sized,
            },
            Kind::Battery => &KindInfo {
                title: "Battery & power",
                hint: "ba",
                description: "Charge, power profile; device batteries and sleep blockers when bigger",
                default_size: (3, 2),
                min_size: (2, 1),
                max_size: (4, 3),
                group: Group::System,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "battery",
                footprint: Footprint::Sized,
            },
            Kind::Volume => &KindInfo {
                title: "Volume",
                hint: "vo",
                description: "Speaker and microphone; outputs and apps when bigger",
                default_size: (3, 3),
                min_size: (2, 1),
                max_size: (4, 4),
                group: Group::Controls,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "audio-volume-high",
                footprint: Footprint::Sized,
            },
            Kind::Brightness => &KindInfo {
                title: "Brightness",
                hint: "br",
                description: "Screen backlight",
                default_size: (3, 1),
                min_size: (2, 1),
                max_size: (4, 2),
                group: Group::Controls,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "video-display",
                footprint: Footprint::Sized,
            },
            Kind::Notifications => &KindInfo {
                title: "Notifications",
                hint: "no",
                description: "Notification history",
                default_size: (4, 5),
                min_size: (3, 2),
                max_size: (6, 10),
                group: Group::Activity,
                can_be_round: false,
                starts_round: false,
                settings: &[],
                icon: "preferences-system-notifications",
                footprint: Footprint::Sized,
            },
            Kind::Tray => &KindInfo {
                title: "Tray",
                hint: "tr",
                description: "Status icons and their menus",
                default_size: (4, 1),
                min_size: (1, 1),
                max_size: (8, 2),
                group: Group::Controls,
                can_be_round: false,
                starts_round: false,
                settings: &[],
                icon: "preferences-desktop",
                footprint: Footprint::Sized,
            },
            Kind::Media => &KindInfo {
                title: "Media player",
                hint: "me",
                description: "Now playing (MPRIS)",
                default_size: (5, 2),
                min_size: (3, 1),
                max_size: (6, 3),
                group: Group::Media,
                can_be_round: false,
                starts_round: false,
                settings: &[],
                icon: "multimedia-player",
                footprint: Footprint::Sized,
            },
            Kind::Session => &KindInfo {
                title: "Session",
                hint: "se",
                description: "Lock, suspend, log out, power off",
                default_size: (4, 1),
                min_size: (3, 1),
                max_size: (6, 2),
                group: Group::Controls,
                can_be_round: false,
                starts_round: false,
                settings: &[Lock, Suspend, Logout, Restart, PowerOff, Confirm],
                icon: "system-shutdown",
                footprint: Footprint::Sized,
            },
            Kind::Clipboard => &KindInfo {
                title: "Clipboard history",
                hint: "cb",
                description: "Records what you copy while it's on the dashboard, in memory only",
                default_size: (4, 4),
                min_size: (3, 2),
                max_size: (6, 8),
                group: Group::Activity,
                can_be_round: false,
                starts_round: false,
                settings: &[],
                icon: "edit-paste",
                footprint: Footprint::Sized,
            },
            Kind::Weather => &KindInfo {
                title: "Weather",
                hint: "we",
                description: "Now and the next days (Open-Meteo)",
                default_size: (4, 2),
                min_size: (2, 1),
                max_size: (6, 4),
                group: Group::Time,
                can_be_round: true,
                starts_round: false,
                settings: &[Location, Units],
                icon: "weather-few-clouds",
                footprint: Footprint::Sized,
            },
            Kind::Memory => &KindInfo {
                title: "Memory",
                hint: "mm",
                description: "RAM and swap, history, biggest apps",
                default_size: (4, 3),
                min_size: (2, 2),
                max_size: (5, 4),
                group: Group::System,
                can_be_round: true,
                starts_round: false,
                settings: &[History, TopApps],
                icon: "utilities-system-monitor",
                footprint: Footprint::Sized,
            },
            Kind::Disks => &KindInfo {
                title: "Disks",
                hint: "di",
                description: "Space per filesystem, read and write",
                default_size: (4, 2),
                min_size: (3, 1),
                max_size: (6, 3),
                group: Group::System,
                can_be_round: true,
                starts_round: false,
                settings: &[HideSystem],
                icon: "drive-harddisk",
                footprint: Footprint::Sized,
            },
            Kind::Network => &KindInfo {
                title: "Network",
                hint: "ne",
                description: "Download and upload, history",
                default_size: (4, 2),
                min_size: (2, 1),
                max_size: (5, 3),
                group: Group::System,
                can_be_round: true,
                starts_round: false,
                settings: &[History],
                icon: "network-transmit-receive",
                footprint: Footprint::Sized,
            },
            Kind::Gpu => &KindInfo {
                title: "GPU",
                hint: "gp",
                description: "GPU load, video memory, temperature",
                default_size: (4, 2),
                min_size: (2, 1),
                max_size: (5, 3),
                group: Group::System,
                can_be_round: true,
                starts_round: false,
                settings: &[History],
                icon: "video-display",
                footprint: Footprint::Sized,
            },
            Kind::ClaudeUsage => &KindInfo {
                title: "Claude usage",
                hint: "cu",
                description: "Plan, 5-hour window, tokens today",
                default_size: (4, 3),
                min_size: (3, 2),
                max_size: (5, 4),
                group: Group::Activity,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "utilities-system-monitor",
                footprint: Footprint::Sized,
            },
            Kind::Mascot => &KindInfo {
                title: "Mascot",
                hint: "ma",
                description: "Schraubi, Zolli or Verschnitti; says what you tell it",
                default_size: (4, 2),
                min_size: (3, 2),
                max_size: (5, 4),
                group: Group::Activity,
                can_be_round: false,
                starts_round: false,
                settings: &[Character, Wildness, Interval, Command, Cowfile],
                icon: "face-smile",
                footprint: Footprint::Sized,
            },
            Kind::KeyboardLayout => &KindInfo {
                title: "Keyboard layout",
                hint: "kb",
                description: "Current layout; click to switch, bigger shows all",
                default_size: (2, 1),
                min_size: (1, 1),
                max_size: (3, 1),
                group: Group::Controls,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "input-keyboard",
                footprint: Footprint::Sized,
            },
            Kind::ColorPicker => &KindInfo {
                title: "Color picker",
                hint: "cp",
                description: "Pick a pixel anywhere; hex copied, recent colors",
                default_size: (3, 2),
                min_size: (2, 1),
                max_size: (4, 3),
                group: Group::Controls,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "color-select",
                footprint: Footprint::Sized,
            },
            Kind::Timer => &KindInfo {
                title: "Timer",
                hint: "ti",
                description: "Countdown with a ring; scroll to set, presets when bigger",
                default_size: (3, 2),
                min_size: (2, 1),
                max_size: (4, 3),
                group: Group::Time,
                can_be_round: true,
                starts_round: true,
                settings: &[],
                icon: "alarm-symbolic",
                footprint: Footprint::Sized,
            },
            Kind::Stopwatch => &KindInfo {
                title: "Stopwatch",
                hint: "sw",
                description: "Laps; a seconds dial when round, the lap list when taller",
                default_size: (3, 3),
                min_size: (2, 1),
                max_size: (4, 4),
                group: Group::Time,
                can_be_round: true,
                starts_round: true,
                settings: &[],
                icon: "chronometer",
                footprint: Footprint::Sized,
            },
            Kind::Notes => &KindInfo {
                title: "Sticky note",
                hint: "nt",
                description: "A note that keeps what you type; name it to have several",
                default_size: (3, 3),
                min_size: (2, 1),
                max_size: (6, 6),
                group: Group::Activity,
                can_be_round: false,
                starts_round: false,
                settings: &[Note],
                icon: "accessories-text-editor",
                footprint: Footprint::Sized,
            },
            Kind::Privacy => &KindInfo {
                title: "Privacy",
                hint: "pr",
                description: "Who uses the microphone, camera or screen; stop screen sharing",
                default_size: (3, 2),
                min_size: (2, 1),
                max_size: (4, 3),
                group: Group::System,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "security-high",
                footprint: Footprint::Sized,
            },
            Kind::NightLight => &KindInfo {
                title: "Night light",
                hint: "nl",
                description: "Warmer screen colors for the evening",
                default_size: (3, 1),
                min_size: (2, 1),
                max_size: (4, 2),
                group: Group::Controls,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "weather-clear-night",
                footprint: Footprint::Sized,
            },
            Kind::RemovableDrives => &KindInfo {
                title: "Removable drives",
                hint: "rd",
                description: "USB drives and SD cards: mount, open, eject",
                default_size: (3, 2),
                min_size: (2, 1),
                max_size: (4, 4),
                group: Group::Devices,
                can_be_round: false,
                starts_round: false,
                settings: &[],
                icon: "drive-removable-media",
                footprint: Footprint::Sized,
            },
            Kind::Phone => &KindInfo {
                title: "Phone",
                hint: "ph",
                description: "KDE Connect: battery, ring to find it, send files",
                default_size: (3, 2),
                min_size: (2, 1),
                max_size: (4, 4),
                group: Group::Devices,
                can_be_round: true,
                starts_round: false,
                settings: &[],
                icon: "smartphone",
                footprint: Footprint::Sized,
            },
            Kind::AudioDevices => &KindInfo {
                title: "Audio devices",
                hint: "au",
                description: "Outputs and inputs: the default, volume, port; the cards' profiles",
                default_size: (4, 5),
                min_size: (3, 3),
                max_size: (6, 8),
                group: Group::Devices,
                can_be_round: false,
                starts_round: false,
                settings: &[],
                icon: "audio-card",
                footprint: Footprint::Sized,
            },
            Kind::SleepTimer => &KindInfo {
                title: "Sleep timer",
                hint: "sl",
                description: "Count down to suspend, hibernate or power off (like sleepy)",
                default_size: (4, 3),
                min_size: (3, 2),
                max_size: (5, 4),
                group: Group::Time,
                can_be_round: true,
                starts_round: false,
                settings: &[SleepWhen, SleepScript, DryRun, KeepAwake],
                icon: "system-suspend",
                footprint: Footprint::Sized,
            },
            Kind::Pomodoro => &KindInfo {
                title: "Pomodoro",
                hint: "po",
                description: "Focus sessions and breaks; a long break every few sessions",
                default_size: (3, 2),
                min_size: (2, 1),
                max_size: (4, 3),
                group: Group::Time,
                can_be_round: true,
                starts_round: true,
                settings: &[FocusMinutes, ShortBreak, LongBreak, Rounds, AutoStart],
                icon: "appointment-soon",
                footprint: Footprint::Sized,
            },
            Kind::About => &KindInfo {
                title: "About",
                hint: "ab",
                description: "Which version this is, its license, and what it is made with",
                default_size: (2, 2),
                min_size: (2, 2),
                max_size: (4, 4),
                group: Group::Activity,
                can_be_round: false,
                starts_round: false,
                settings: &[],
                icon: "help-about",
                footprint: Footprint::Sized,
            },
            Kind::NiriDashInfo => &KindInfo {
                title: "niri-dash info",
                hint: "ni",
                description: "Version, source, commit and build: what this niri-dash is made of",
                default_size: (4, 4),
                min_size: (3, 3),
                max_size: (6, 6),
                group: Group::Activity,
                can_be_round: false,
                starts_round: false,
                settings: &[],
                icon: "help-about",
                footprint: Footprint::Sized,
            },
        }
    }
}

/// The fixed facts about a kind of widget.
pub type KindInfo = niri_dash_board::KindInfo<Kind>;

/// Which widgets belong together on a dashboard. The order here is the order
/// [`crate::autolayout`] lays the groups out in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, IntoStaticStr, VariantArray)]
pub enum Group {
    /// Clocks, calendars, the weather and timers.
    Time,
    /// What is going on: windows, notifications, sessions, notes.
    Activity,
    Media,
    /// The machine's health: load, memory, disks, battery.
    System,
    /// Radios and things plugged in.
    Devices,
    /// Sliders, switches and buttons.
    Controls,
}

impl Group {
    /// Its name in the manual, the widget picker's filter and the state file.
    pub fn name(self) -> &'static str {
        self.into()
    }
}

/// Kinds that like to sit side by side ([`crate::autolayout`]'s "Neighbours"), every pair among
/// them, to this degree. A line with two kinds is one pair; a negative number is a dislike.
pub const AFFINITIES: &[(&[Kind], f32)] = {
    use Kind::*;
    &[
        // Time.
        (&[Clock, Calendar], 1.0),
        (&[Clock, Weather], 0.6),
        (&[Calendar, Weather], 0.5),
        (&[Timer, Stopwatch], 0.9),
        (&[Clock, Timer], 0.5),
        (&[Clock, Stopwatch], 0.4),
        (&[Pomodoro, Timer], 0.9),
        (&[Pomodoro, Stopwatch], 0.6),
        (&[Pomodoro, Clock], 0.4),
        (&[Pomodoro, Notes], 0.4),
        (&[SleepTimer, Session], 0.7),
        (&[SleepTimer, Battery], 0.5),
        (&[SleepTimer, Timer], 0.4),
        (&[SleepTimer, Clock], 0.4),
        // Sliders and switches that change the room.
        (&[Volume, Brightness], 1.0),
        (&[Brightness, NightLight], 0.9),
        (&[Volume, NightLight], 0.4),
        (&[Volume, Media], 0.7),
        (&[Volume, Privacy], 0.3),
        // Radios and what plugs in.
        (&[Wifi, Bluetooth], 1.0),
        (&[Wifi, Network], 0.7),
        (&[Bluetooth, Phone], 0.6),
        (&[Phone, RemovableDrives], 0.5),
        (&[AudioDevices, Volume], 0.8),
        (&[AudioDevices, Bluetooth], 0.5),
        (&[Battery, Wifi], 0.3),
        (&[Battery, Bluetooth], 0.3),
        // The machine's load.
        (&[SystemMonitor, Memory, Gpu], 0.9),
        (&[SystemMonitor, Disks, Network], 0.7),
        (&[Memory, Disks], 0.5),
        (&[Gpu, Network], 0.4),
        (&[Disks, RemovableDrives], 0.7),
        (&[Battery, SystemMonitor], 0.4),
        // What is going on.
        (&[ClaudeSessions, ClaudeUsage], 1.0),
        (&[ClaudeSessions, Windows], 0.4),
        (&[Notifications, Tray], 0.6),
        (&[Notifications, Windows], 0.2),
        (&[Notes, Clipboard], 0.6),
        (&[Clipboard, ColorPicker], 0.4),
        (&[Notes, ClaudeSessions], 0.3),
        (&[Notes, Timer], 0.2),
        (&[About, NiriDashInfo], 0.8),
        // The tray and its neighbours.
        (&[Tray, KeyboardLayout], 0.5),
        (&[Tray, Session], 0.3),
        (&[Session, Battery], 0.4),
        (&[Media, Mascot], 0.2),
        // Dislikes: mixing these up is a click away from a mistake, or just noisy.
        (&[Session, Windows], -0.5),
        (&[Session, Notifications], -0.2),
        (&[Session, ClaudeSessions], -0.3),
    ]
};

impl Tile for Kind {
    type Group = Group;
    type Opt = crate::widget_settings::Opt;
    type Settings = Vec<(String, kdl::KdlValue)>;

    const ALL: &'static [Kind] = Kind::VARIANTS;

    const AFFINITIES: &'static [(&'static [Kind], f32)] = AFFINITIES;

    fn info(self) -> &'static KindInfo {
        Kind::info(self)
    }

    fn name(self) -> &'static str {
        Kind::name(self)
    }
}

/// How a widget's description reads here, where the compositor lacks what it needs (None: as
/// usual), and whether it can't work here at all.
pub fn caveat(caps: Capabilities, kind: Kind) -> Option<(String, bool)> {
    match kind {
        // KWin offers the list to programs with a desktop entry that asks for it.
        Kind::Windows if !caps.windows && caps.compositor == Compositor::Kwin => Some((
            "Open windows (KWin gives no window list: run niri-dash desktop-entries)".into(),
            true,
        )),
        Kind::Windows if !caps.windows => Some((
            format!("Open windows by workspace ({})", caps.unavailable()),
            true,
        )),
        // There are no workspaces to group them by.
        Kind::Windows if caps.compositor == Compositor::Kwin => {
            Some(("Open windows".into(), false))
        }
        Kind::ClaudeSessions if !caps.windows => {
            Some(("Running Claude Code sessions".into(), false))
        }
        Kind::Privacy if !caps.screencast => Some((
            format!(
                "Who uses the microphone or camera (screen sharing {})",
                caps.unavailable()
            ),
            false,
        )),
        Kind::Notifications if !caps.notifications_server => {
            Some(("Pause Plasma's notification pop-ups".into(), false))
        }
        Kind::NightLight if caps.night_light_native => {
            Some(("Pause or resume Plasma's night light".into(), false))
        }
        Kind::KeyboardLayout if !caps.keyboard_layouts => {
            Some((format!("Keyboard layouts ({})", caps.unavailable()), true))
        }
        Kind::ColorPicker if !caps.color_picker => {
            Some((format!("Color picker ({})", caps.unavailable()), true))
        }
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// The sources a standalone app of `kind` has to run. Clock and calendar tick on their own, the
/// clipboard comes from the Wayland side.
pub fn feeds(kind: Kind) -> BitFlags<Feed> {
    match kind {
        Kind::Clock | Kind::Calendar | Kind::Clipboard | Kind::Session => BitFlags::empty(),
        Kind::SystemMonitor | Kind::Memory | Kind::Disks | Kind::Network | Kind::Gpu => {
            Feed::Perf.into()
        }
        Kind::Windows => Feed::Compositor.into(),
        Kind::ClaudeSessions => Feed::Claude.into(),
        Kind::ClaudeUsage => Feed::ClaudeUsage.into(),
        Kind::Wifi => Feed::Wifi.into(),
        Kind::Bluetooth => Feed::Bluetooth.into(),
        Kind::Battery => Feed::Power | Feed::Inhibit,
        Kind::Volume => Feed::Audio.into(),
        Kind::Brightness => Feed::Brightness.into(),
        Kind::Notifications => Feed::Notifications.into(),
        Kind::Tray => Feed::Tray.into(),
        Kind::Media => Feed::Media.into(),
        Kind::Weather => Feed::Weather.into(),
        Kind::Mascot => BitFlags::empty(),
        Kind::Privacy => Feed::Compositor | Feed::Privacy,
        Kind::Notes => BitFlags::empty(),
        Kind::Timer => Feed::Notifications.into(),
        Kind::Stopwatch => BitFlags::empty(),
        Kind::ColorPicker => BitFlags::empty(),
        Kind::KeyboardLayout => Feed::Compositor.into(),
        // A standalone night-light app asks the daemon, which holds the gamma control (or the
        // pause of KWin's night light).
        Kind::NightLight => Feed::NightLight.into(),
        Kind::RemovableDrives => Feed::Drives.into(),
        Kind::Phone => Feed::Phone.into(),
        Kind::AudioDevices => Feed::Audio.into(),
        // The sleep timer's actor always runs; there is nothing to watch.
        Kind::SleepTimer => BitFlags::empty(),
        // Its notices are local ones, like the timer's.
        Kind::Pomodoro => Feed::Notifications.into(),
        Kind::About => BitFlags::empty(),
        Kind::NiriDashInfo => BitFlags::empty(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Whether a standalone app keeps running when its window closes, so the next `niri-dash app`
/// shows it again with its state. The clipboard does: its history is what it is for.
pub fn resident(kind: Kind) -> bool {
    kind == Kind::Clipboard
}

#[cfg(not(target_arch = "wasm32"))]
/// Whether a kind gets an entry. Notifications don't: while the dashboard runs it owns the
/// notification history, and a separate app would show an empty list.
pub fn listed(kind: Kind) -> bool {
    kind != Kind::Notifications
}

/// Where the weather comes from: the first weather widget's settings, over the top-level
/// `weather` node (the one place to give coordinates).
pub fn weather_config(layout: &Layout, us: bool) -> WeatherConfig {
    use crate::widget_settings::{Opt, get_str};
    let mut cfg = layout.weather.clone();
    let no_global = cfg == WeatherConfig::default();
    if let Some(w) = layout
        .board
        .widgets
        .iter()
        .find(|w| w.kind == Kind::Weather)
    {
        let set = |o: Opt| w.settings.iter().any(|(k, _)| k == o.as_ref());
        if set(Opt::Location) {
            cfg.location = Some(get_str(&w.settings, Opt::Location, us));
            cfg.coords = None;
        }
        if set(Opt::Units) || no_global {
            cfg.fahrenheit = get_str(&w.settings, Opt::Units, us) == "fahrenheit";
        }
    }
    cfg
}

/// The kind as Slint's `WidgetKind` (ui/tiles/kinds.slint), and back.
pub fn kind_to_ui(k: Kind) -> WidgetKind {
    match k {
        Kind::Clock => WidgetKind::Clock,
        Kind::Calendar => WidgetKind::Calendar,
        Kind::SystemMonitor => WidgetKind::SystemMonitor,
        Kind::Windows => WidgetKind::Windows,
        Kind::Wifi => WidgetKind::Wifi,
        Kind::Bluetooth => WidgetKind::Bluetooth,
        Kind::Battery => WidgetKind::Battery,
        Kind::Volume => WidgetKind::Volume,
        Kind::Brightness => WidgetKind::Brightness,
        Kind::Notifications => WidgetKind::Notifications,
        Kind::Tray => WidgetKind::Tray,
        Kind::ClaudeSessions => WidgetKind::ClaudeSessions,
        Kind::Clipboard => WidgetKind::Clipboard,
        Kind::Weather => WidgetKind::Weather,
        Kind::Memory => WidgetKind::Memory,
        Kind::Disks => WidgetKind::Disks,
        Kind::Network => WidgetKind::Network,
        Kind::Gpu => WidgetKind::Gpu,
        Kind::ClaudeUsage => WidgetKind::ClaudeUsage,
        Kind::Media => WidgetKind::Media,
        Kind::Session => WidgetKind::Session,
        Kind::Mascot => WidgetKind::Mascot,
        Kind::Privacy => WidgetKind::Privacy,
        Kind::NightLight => WidgetKind::NightLight,
        Kind::RemovableDrives => WidgetKind::RemovableDrives,
        Kind::Phone => WidgetKind::Phone,
        Kind::AudioDevices => WidgetKind::AudioDevices,
        Kind::Notes => WidgetKind::Notes,
        Kind::Timer => WidgetKind::Timer,
        Kind::Stopwatch => WidgetKind::Stopwatch,
        Kind::ColorPicker => WidgetKind::ColorPicker,
        Kind::KeyboardLayout => WidgetKind::KeyboardLayout,
        Kind::SleepTimer => WidgetKind::SleepTimer,
        Kind::Pomodoro => WidgetKind::Pomodoro,
        Kind::About => WidgetKind::About,
        Kind::NiriDashInfo => WidgetKind::NiriDashInfo,
    }
}

pub fn kind_from_ui(k: WidgetKind) -> Kind {
    Kind::iter()
        .find(|&x| kind_to_ui(x) == k)
        .expect("every widget kind is a kind")
}

#[cfg(test)]
mod arrange_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn said(compositor: Compositor, kind: Kind) -> Option<(String, bool)> {
        caveat(Capabilities::for_compositor(compositor, true), kind)
    }

    /// Where a widget can't work, it says so the same way, naming the platform.
    #[test]
    fn caveats_name_the_platform() {
        assert_eq!(said(Compositor::Niri, Kind::Windows), None);
        assert_eq!(
            said(Compositor::Kwin, Kind::Windows),
            Some((
                "Open windows (KWin gives no window list: run niri-dash desktop-entries)".into(),
                true
            ))
        );
        assert_eq!(
            said(Compositor::Other, Kind::Windows),
            Some((
                "Open windows by workspace (not available on this desktop)".into(),
                true
            ))
        );
        // Once KWin has let us bind the list.
        let mut granted = Capabilities::for_compositor(Compositor::Kwin, true);
        granted.windows = true;
        assert_eq!(
            caveat(granted, Kind::Windows),
            Some(("Open windows".into(), false))
        );
        assert_eq!(
            said(Compositor::Kwin, Kind::Privacy),
            Some((
                "Who uses the microphone or camera (screen sharing not available on KDE Plasma)"
                    .into(),
                false
            ))
        );
        assert_eq!(
            said(Compositor::Other, Kind::KeyboardLayout),
            Some((
                "Keyboard layouts (not available on this desktop)".into(),
                true
            ))
        );
        assert_eq!(
            said(Compositor::Other, Kind::ColorPicker),
            Some(("Color picker (not available on this desktop)".into(), true))
        );
        assert_eq!(said(Compositor::Kwin, Kind::ColorPicker), None);
    }

    /// The values of `export enum <name> { ... }` in a Slint file.
    fn slint_enum<'a>(src: &'a str, name: &str) -> Vec<&'a str> {
        let head = format!("export enum {name} {{");
        let start = src.find(&head).expect("the enum is declared") + head.len();
        let end = start + src[start..].find('}').expect("the enum is closed");
        src[start..end]
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .collect()
    }

    /// Every kind has a Slint `WidgetKind` value spelled like its config name, Rust maps it to
    /// that value, and ui/tiles/body.slint shows a widget for it.
    #[test]
    fn every_kind_has_a_slint_widget() {
        let data = include_str!("../../ui/tiles/kinds.slint");
        let body = include_str!("../../ui/tiles/body.slint");
        let values = slint_enum(data, "WidgetKind");
        for kind in Kind::iter() {
            let name = kind.name();
            assert!(
                values.contains(&name),
                "ui/tiles/kinds.slint: WidgetKind has no `{name}`"
            );
            assert_eq!(
                format!("{:?}", kind_to_ui(kind)),
                format!("{kind:?}"),
                "kind_to_ui maps {kind:?} to the wrong WidgetKind"
            );
            let arm = format!("if root.inst.kind == WidgetKind.{name}:");
            assert!(
                body.contains(&arm),
                "ui/tiles/body.slint has no `{arm}` arm"
            );
        }
        assert_eq!(
            values.len(),
            Kind::iter().count(),
            "WidgetKind has values that are no Kind: {values:?}"
        );
    }

    /// The app's side of the line, where naming a kind is the point: this module, the widgets'
    /// own modules and Slint files, and the hooks the dashboard calls on the app. Everything else
    /// is the dashboard, which knows a kind only through this module: a new file is the
    /// dashboard's until it is listed here.
    const APP_SIDE: &[&str] = &[
        "src/tiles/",
        "src/app/tiles.rs",
        "src/cli/say.rs",
        // The widgets' own modules.
        "src/app/audio.rs",
        "src/app/clipboard.rs",
        "src/app/clock.rs",
        "src/app/color_picker.rs",
        "src/app/devices.rs",
        "src/app/feeds.rs",
        "src/app/info.rs",
        "src/app/mascots.rs",
        "src/app/night_light.rs",
        "src/app/notes.rs",
        "src/app/notifications.rs",
        "src/app/pomodoro.rs",
        "src/app/power.rs",
        "src/app/privacy.rs",
        "src/app/sleeper.rs",
        "src/app/timer.rs",
        "src/cowfile.rs",
        "src/mascots.rs",
        "src/pomodoro.rs",
        "src/timer.rs",
        "src/zones.rs",
        "ui/tiles/",
        "ui/widgets/",
    ];

    /// Where `text` names one kind: `Kind::Clock` or `WidgetKind::Clock` (or `Kind::*`) in Rust,
    /// `WidgetKind.clock` in Slint. Other enums ending in `Kind` (`PointerEventKind::Press`)
    /// don't count.
    fn names_a_kind(text: &str, slint: bool) -> bool {
        let pattern = if slint { "WidgetKind." } else { "Kind::" };
        text.match_indices(pattern).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + pattern.len()..].chars().next();
            let whole = !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                || text[..at].ends_with("Widget");
            let variant = if slint {
                after.is_some_and(|c| c.is_ascii_lowercase())
            } else {
                after.is_some_and(|c| c.is_ascii_uppercase() || c == '*')
            };
            whole && variant
        })
    }

    fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("a source directory") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs" || e == "slint") {
                found.push(path);
            }
        }
    }

    /// The dashboard names no kind of widget: each kind's facts, hooks and Slint body are this
    /// module's and ui/tiles/'s, so another app's tiles could take their place.
    #[test]
    fn the_dashboard_names_no_kind() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        sources(&root.join("src"), &mut files);
        sources(&root.join("ui"), &mut files);
        let mut crossings = Vec::new();
        for path in files {
            let name = path
                .strip_prefix(root)
                .expect("under the crate")
                .to_string_lossy()
                .replace('\\', "/");
            if APP_SIDE.iter().any(|side| name.starts_with(side)) {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a readable source");
            // Tests may name what they test with.
            let code = text
                .find("#[cfg(test)]\nmod tests")
                .map_or(text.as_str(), |end| &text[..end]);
            let slint = name.ends_with(".slint");
            for (number, line) in code.lines().enumerate() {
                let comment = line.trim_start().starts_with("//");
                if !comment && names_a_kind(line, slint) {
                    crossings.push(format!("{name}:{}: {}", number + 1, line.trim()));
                }
            }
        }
        assert!(
            crossings.is_empty(),
            "the dashboard names kinds of widget; move what it knows about them to src/tiles \
             (or ui/tiles), or list the file in APP_SIDE if it is a widget's own:\n{}",
            crossings.join("\n")
        );
    }

    #[test]
    fn names_a_kind_tells_kinds_from_other_enums() {
        assert!(names_a_kind("if kind == Kind::Weather {", false));
        assert!(names_a_kind("    use Kind::*;", false));
        assert!(names_a_kind("crate::tiles::Kind::Mascot.name()", false));
        assert!(names_a_kind("WidgetKind::Clock => 1,", false));
        assert!(!names_a_kind("PointerEventKind::Press { .. } => {}", false));
        assert!(!names_a_kind("Kind::iter().count()", false));
        assert!(!names_a_kind("let k: Kind = kind;", false));
        assert!(names_a_kind(
            "if root.inst.kind == WidgetKind.clock: Clock {}",
            true
        ));
        assert!(!names_a_kind(
            "in-out property <WidgetKind> drag-kind;",
            true
        ));
    }
}
