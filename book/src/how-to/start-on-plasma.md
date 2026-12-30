# How to start niri-dash on KDE Plasma

1. Start `niri-dash` at login: run `niri-dash autostart` once. It writes `niri-dash.desktop` into
   `~/.config/autostart`, which shows up in System Settings under **Autostart**;
   `niri-dash autostart --remove` takes it away again. (Or, in **Autostart**, choose **Add New** →
   **Login Script** and pick the `niri-dash` binary.)
2. Bind a key to `niri-dash toggle`. In System Settings, open **Keyboard** → **Shortcuts** →
   **Add New** → **Command or Script**. System Settings writes a desktop entry for the command
   into `~/.local/share/applications`; add `StartupNotify=false` to it. Otherwise KDE bounces the
   launch icon for a few seconds after every toggle: the toggle hands the request to the running
   dashboard and exits, so no new window ends the feedback.
3. Run `niri-dash desktop-entries` once, and restart niri-dash. KWin gives the window list only to
   programs whose desktop file asks for it, and these entries do. Without it the windows widget
   is not available. (Going to a Claude session's window works without it.)

Some widgets and commands don't work on Plasma, and a few go through Plasma instead. See
[KDE Plasma](../reference/plasma.md) for the list.
