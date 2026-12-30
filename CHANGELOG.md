# Changelog

All notable changes to niri-dash, niri-dash-system and niri-dash-board. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

- **config.kdl and state.json say their format's version:** `version 1` at the top of
  config.kdl, `"version": 1` in state.json. A file without one is version 1. A file from a newer
  niri-dash is read as well as it can be and never written over: edits on the dashboard are
  refused with a message saying why.

### Changed

- **`niri-dash quit` waits until the daemon has stopped,** so a `niri-dash daemon` or `toggle`
  right after it starts a new one. It used to return at once, while the old one still took about
  a fifth of a second to go: the new daemon found it listening and refused ("already running"),
  and `toggle` handed it the toggle and left nothing running. `niri-dash app <widget> --quit`
  waits the same way.
- Slint and slint-build are pinned to the exact version of i-slint-core, so `cargo install`
  without `--locked` doesn't pair a newer code generator with the older runtime.

### Fixed

- Two daemons started at the same moment could both take the control socket, one of them then
  running where no command reached it, or fail with "Address already in use". A lock beside the
  socket lets one start and tells the other one is running; the same for standalone apps.

## 1.0.0-rc.2 - 2026-12-30

### Added

- **`u` undoes changes to the layout,** the 50 latest, one at a time: removing, adding, moving
  and resizing (with the pointer or by keys), reshaping, pinning, arranging, resetting. A whole
  move or resize mode is one change, and so is a row of Arrange and Shuffle presses. It works on
  the bare dashboard, in edit mode and in the toolbar of a widget opened for adjusting. A widget
  brought back returns to its place in config.kdl with its comments and settings. The Arrange
  tab's Undo button is the same undo.
- **`q` is Escape's other key:** it steps back out of a mode, a widget or edit mode, and on the
  bare dashboard it puts the dashboard away. A text field keeps it as text.
- **`h` `j` `k` `l` on the bare dashboard** (and the arrows, and Tab) go into a widget: the one
  entered last, or else the top-left one.
- **Ctrl+D and Ctrl+U** move the cursor half a view in every list that has a cursor (windows,
  notifications, clipboard, Wi-Fi, Bluetooth, Claude sessions, keyboard layouts, build info).
- **A widget's own hint label:** `hint="x"` in config.kdl. Lower-case letters and digits, not
  starting with `f` or `q`, and not clashing with a kind's label or another widget's.
- **An audio devices widget** (`audio-devices`, hint `au`), like the audio page of KDE's System
  Settings: the outputs and inputs with the default, each one's volume and mute, and its port
  (speakers or headphones; an unplugged jack is greyed out), and the sound cards' profiles. It
  goes through PipeWire's PulseAudio server (`pactl`). `o` `i` `c` switch its tabs.
- **A click on a widget goes into it,** as its hint label does, so the keys are where the pointer
  was. The click still does what it was on (a button, a row).
- The build info widget says which graphics API and GPU draw the dashboard
  ("FemtoVG, OpenGL ES 3.2 Mesa …" and the device), not only "OpenGL ES".
- **`niri-dash autostart` starts the daemon at login,** on KDE Plasma: it writes
  `niri-dash.desktop` into `~/.config/autostart`, running this binary's `daemon`.
  `--remove` takes it away again, and a file of that name that niri-dash didn't write is left
  alone. On niri it says to use `spawn-at-startup` instead.
- **config.kdl changed by someone else is picked up:** an editor's change, or a dotfiles sync,
  wins over what the dashboard had, and the dashboard lays it out again, its widgets' ids kept.
  While the file doesn't parse, that is said once, and changes from the dashboard are refused
  with a toast until it does. A theme file that changes is shown right away.
- In the web version, a change in another tab reaches this one, and wins as an editor's does.
- **niri-dash-board, a new crate:** the dashboard without its tiles. The grid, placement, reflow
  and refit, pins, snapshots, the auto-layouts and keyboard navigation, generic over a `Tile`
  trait for any closed set of tile kinds. A kind may have a fixed footprint of its own (rows of
  cells), which turns by quarters, and a board may also not push. niri-dash's widgets are one
  such set.
- **niri-dash-system: the store,** an applet that owns config.kdl and state.json: ops on
  config.kdl made on a version of it, `StateOp`s on state.json, and events when someone else
  changed the file. The KDL helpers, `Shape`, `Rect`, `State` and the paths came with it from
  niri-dash.

### Changed

- **Hint labels are two letters per kind of widget,** the same wherever the widget is and
  whatever is beside it: `vo` volume, `cl` clock, `no` notifications, `wf` Wi-Fi. Two of one kind
  are numbered (`cl1`, `cl2`). They used to be the start of the name, as short as the other
  widgets allowed, so adding a widget could change another's label. The manual's widget
  reference lists them.
- **Sizes, places and the grid in config.kdl are whole numbers:** `col=1.5` is warned about and
  left out, where it used to be rounded.
- **Edit mode has two panes,** the widgets and the sidebar, and Tab goes from one to the other.
  `h` `j` `k` `l` and the arrows always move in the pane that has the keys; `[` and `]` switch
  the sidebar's tabs; Enter or `s` opens a picked widget's settings. `w` `a` `s` `d` no longer
  steer edit mode.
- **`s` in a widget opens only its settings card,** without the sidebar, and so does the settings
  button of a widget opened for adjusting. Escape goes back into the widget; Ctrl+E opens the
  rest of edit mode with the widget picked.
- **Tab stays in a settings card,** going round its rows; only Escape leaves the card.
- **`d` `x` and `D` `X` mean the same in every list:** `d` and `x` remove the item under the
  cursor (dismiss, remove, eject, disconnect, close), `D` and `X` all of them. Clearing all, and
  `r` on a timer with time on the clock, take a second press.
- **Volume and brightness: `0` is the lowest level,** and `1` to `9` are 10 to 90 %. `0` used
  to be 100 %.
- **An expanded widget blurs the others behind it** where the renderer can (the GPU renderer),
  with less dimming. The software renderer dims as before.

- **Corners nest evenly.** Whatever sits inside something rounded has its container's corners
  less the padding between them, so the space between the two curves is the same all the way
  round. The style variable `radius-small` is gone: inner corners are `radius` less `padding`. A
  style that still sets it gets a warning and is otherwise read as before. The default `radius`
  is 28 (was 20), so buttons keep their 12px corners; `soft` is 34 and `compact` 18.
- **Segmented controls.** The power profiles, the sleep timer's modes (when listed) and the
  Wi-Fi security and sign-in method choices look like the sidebar's tabs. In a strip of buttons
  (these, the forecast, the session buttons) only the ends are round, and the pieces are 4px
  apart. In a list, only the top of the first row and the bottom of the last are round.
- **Calendar days** have the card's corners scaled down to their size, so they follow the style
  rather than always being circles.
- **Sleep timer:** Arm keeps its width as it turns into Pause and Resume, so Abort no longer
  moves; the two sit in the middle.
- **Battery widget:** without a battery, "On AC power" is said once, not twice.

- **niri-dash-system: a system is one actor, and no queue is unbounded.** The dashboard sends
  one `Command` enum through one sink and gets one `Event` enum back. Breaking for anyone using
  the crate:
  - `live()`, `simulated()` and `mock()` return a `System { commands, caps }` in place of
    `Started { senders, caps }`. Send with `system.commands.tell(wifi::Command::Toggle)`; every
    applet's `Command` converts into `Command`, and back with `TryFrom`.
  - Removed: `Senders`, `Inboxes`, `channels()`, `Started`, `Received` (now `Command`), and the
    re-exports of `UnboundedSender`, `UnboundedReceiver` and `unbounded_channel` (now `Sender`,
    `Receiver` and `channel`).
  - `Sink::new` takes a name for the log, and `Sink::send` returns `Refused::{Full, Closed}` in
    place of `Closed`. `Sink::queue(name, cap)` makes a sink with its async receiver, and
    `System::inbox()` a system's command queue.
  - Every queue has a fixed length (`COMMAND_QUEUE`, `EVENT_QUEUE`). What can wait for room
    waits; what can't (the UI thread, a source reporting an event) drops the value and logs a
    warning.
  - Commands of different applets now arrive in the order they were sent.
- **niri-dash-system: the protocol names no desktop.** Commands go one way and results come
  back as events; nothing in it says which desktop does the work. Breaking for anyone using the
  crate:
  - Night light is one set of commands wherever it runs: `night_light::Command::Apply { cmd,
    announce }` and `Restore { on, kelvin }` replace `Gamma` and `Kwin`, and
    `night_light::Event::State(State)` replaces `Event::Kwin(NightLightState)`. The system warms
    the screen itself or pauses the desktop's own; `State::schedule` is set where it is the
    desktop's. `NightLightState` is gone, and so is `Capabilities::gamma` (`State::available`
    says it).
  - `host::Command::FocusedOutput { reply }` is gone. The system reports where the dashboard
    would appear as `host::Event::Output(Option<Output>)` (new: `Event::Host`), once before
    `live()` returns and again when it changes. With it goes the `oneshot` re-export.
  - `Options::wayland` is a `bool`: the system opens its own Wayland connection, so no
    smithay-client-toolkit type is in the API. `Options::gamma` is `hold_night_light`.
  - `Compositor` and `Capabilities` are `#[non_exhaustive]`, so another desktop or capability
    isn't a breaking change. `Capabilities::for_compositor` takes the compositor and the
    clipboard.
  - The mock's `Demo` has a `night_light`.
- On Plasma, the night-light widget says "the system settings" where it said "System Settings".
- Resize mode: Shift pulls the opposite side in, so an edge moves the way of the key (Shift+l
  pulls the left side in, Shift+h the right, Shift+j the top, Shift+k the bottom).
- The Wi-Fi password prompt is one line tall, and the network list gets the rest of the tile.

### Fixed

- **The sidebar slid in only sometimes:** often it was just there, or came in halfway. An
  animation started at the time of the dashboard's last wake-up, up to a second earlier while
  it sat idle, and so had already run out by its first frame. Every key, click and command now
  brings the animation clock up to date first, so every animation (not only the sidebar's)
  starts from the start.
- **"style.radius-small: no longer used" after every settings change.** The bundled styles
  written into `styles/` before `radius-small` went away still set it, and every save to
  config.kdl (a time zone, say) reloaded the theme and toasted the warning again. A style file
  that is still the old bundled text word for word is replaced by the current one, and a
  theme's problems are toasted when they change, not on every reload.
- Brightness on desktops: with nothing in `/sys/class/backlight`, the slider moved but nothing
  changed. On KDE Plasma it now goes through PowerDevil (`org.kde.ScreenBrightness`), which
  covers external monitors (DDC/CI, or KWin dimming an HDR screen). With nothing to control, a
  toast says so.
- A Wi-Fi password prompt opened by a click or by NetworkManager takes the keyboard, so the
  password can be typed right away. Escape leaves the field, and a second Escape cancels.
- Tab in a text field stays in its widget instead of jumping to a text field in another widget
  (Tab in the Wi-Fi password no longer lands in the sleep timer). In the hidden network form,
  Tab from the name stops on the security choice.
- In move and resize modes, clicks and wheel turns no longer reach the widget being moved, and
  Tab and Shift+Tab stay inside it.
- A held Escape no longer closes the dashboard: getting out of a widget stops at the dashboard,
  and closing it takes a press of its own.
- While typing a hint label, Backspace takes back the last letter instead of all of them.
- The tips' lower line leaves out keys that do nothing just now (`u` with nothing to undo
  showed as a bare key cap).
- Buttons that change their text when pressed keep their width: Restart and Power off turning
  into "Confirm" no longer push the buttons beside them, nor does Wi-Fi's Share turning into
  Hide.
- A failure that comes while the dashboard is away is toasted when it next comes up. Lock, Log
  out and the others hide the dashboard before their command runs, so a missing screen locker
  went unnoticed.
- **Quitting keeps what was just changed:** `niri-dash quit` ended the process before the last
  changes to config.kdl and state.json were written, and before notes typed in the last second
  were saved. Now the files are written first.
- **Saving config.kdl keeps a symlink a symlink.** A config.kdl linked from a dotfiles
  directory was replaced by a plain file on the first save, and the dotfiles copy stopped
  changing.
- **Programs on the session bus can't bring the dashboard down:** a notification image or a
  tray icon whose pixels don't fill the size it claims is dropped. One claiming a huge size used
  to abort the dashboard, and a short tray icon panicked it.
- A sleep timer set for longer than the calendar goes (`100000000w`) shows without an end time,
  and `niri-dash say --for` with more seconds than the clock counts stays until clicked. Both
  used to crash the dashboard.
- Pomodoro: with more than 4 sessions per round, a restart no longer forgets the ones past the
  fourth.
- With `WAYLAND_DISPLAY` set to the socket's full path (`/run/user/1000/wayland-1`), which
  Wayland allows, niri-dash starts; its control socket's name used to point into directories
  that don't exist.
- The night-light app's switch on niri does what it shows, also when night light was changed
  elsewhere meanwhile.
- Cover art and notification images from a local file show when the file's path has letters
  beyond ASCII, brackets, `#` or other escapes in its `file://` URI.
- The switches' focus ring is no longer cut off in the Wi-Fi and Bluetooth details lists, nor at
  the bottom of the last row.

## 1.0.0-rc.1 - 2026-11-16

The first release candidate.
