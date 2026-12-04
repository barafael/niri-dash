# Keyboard

Keys fall into three levels: the dashboard, inside a widget, and edit mode, with two modes on top
(moving and resizing a widget). Escape, or `q`, always steps back one level. Held down, Escape
stops at the bare dashboard; putting that away takes a press of its own.

The **quick tips** along the bottom list every key that works right now, in two lines: the
entered widget's own keys above, the dashboard's below. A widget's key is listed only where it
does something (`u` unmounts shows on a mounted volume), and a key that isn't listed does
nothing. A widget blown up with `e`, and a standalone app, show the tips under their own content.

![Inside the notifications widget: its keys on the upper line, the dashboard's on the lower](../images/keys-widget.png)

![Pressing `f` labels every widget](../images/keys-labels.png)

## On the dashboard

| Key | Does |
|---|---|
| `f` | Labels every widget with two letters of its kind's, the same wherever it is: `vo` volume, `ca` calendar, `cl` clock, `no` notifications, `cs` claude-sessions ([all of them](widgets.generated.md)). Two widgets of one kind are numbered: `cl1`, `cl2`. |
| *a label* | Goes into that widget. |
| A click on a widget | Goes into it too, as its label would, and still does what it was on (a button, a row). |
| Backspace | Takes back the last letter you typed of a label. |
| `h` `j` `k` `l`, the arrows, Tab | With no widget entered: go into the one entered last, or else the top-left one. |
| Ctrl+`h` `j` `k` `l` (or `H` `J` `K` `L`) | From inside a widget: goes to the neighbouring widget. |
| `u` | Takes back the last change to the layout (see [Undo](#undo)). |
| Ctrl+E | Opens edit mode. From inside a widget, edit mode starts with that widget picked. |
| Escape, `q` | Leaves the widget. On the bare dashboard, closes it. |

A standalone app (`niri-dash app <widget>`) starts inside its widget.

## Inside a widget

| Key | Does |
|---|---|
| `j` `k` | Moves between rows and buttons. Turns a knob or a lone slider down and up. |
| `h` `l` | Moves sideways, or changes a slider. |
| Tab, Shift+Tab | Steps through the stops. From a text field too: Tab never leaves the widget, and from one field into the next it keeps typing. |
| Enter, Space | Presses. Space is a key of its own where the tips list it (play and pause). |
| `g` `G` | Jumps to the first or last item, where there are more than two. |
| Ctrl+`d` Ctrl+`u` | Moves the cursor half a view down or up a long list (windows, notifications, networks, …). A list that is only to be read (a network's details, what blocks sleep, the laps) scrolls instead. |
| `y` (or Ctrl+C) | Copies what is under the cursor, where the tips list it. |
| `e` | Blows the widget up in the middle of the dashboard (round widgets open into their full form). `e` or Escape puts it back. |
| `s` | Opens the widget's settings in a card, the same as in edit mode but without the sidebar. Escape goes back into the widget; Ctrl+E opens the rest of edit mode, the widget picked. |
| Ctrl+`m` | Moves the widget: [move mode](#moving-and-resizing). |
| Ctrl+`r` | Resizes the widget: [resize mode](#moving-and-resizing). |
| Enter on a text field | Types into it. Escape gets you out again. |
| Escape, `q` | Closes what is open in the widget (a prompt, a page), then leaves it. |

Widgets have letters of their own. The same letters do the same job everywhere: `d` or `x`
removes the item under the cursor, `D` or `X` all of them.

What can't be taken back waits for its key a second time: the first `D` only arms clearing all,
and the tip says *again: clear all*. Any other key, or three seconds, lets it go. The keys that
ask are marked *(twice)* below.

| Widget | Key | Does |
|---|---|---|
| Windows | `d` or `x` | Closes the window. |
| Notifications | `d` or `x` | Dismisses the notification. |
| | `D` or `X` | Clears all *(twice)*. |
| | `z` | Shows the do-not-disturb choices. |
| Clipboard | `d` or `x` | Removes the entry. |
| | `D` or `X` | Clears the history *(twice)*. |
| Tray | `m` | Opens the icon's menu. In a menu, however it was opened: `j` `k` move, Enter picks, `q` or Escape closes. |
| Wi-Fi | `r` | Rescans. |
| | `t` | Turns Wi-Fi on and off. |
| | `d` or `x` | Disconnects. |
| | `i` | Types into the field under the cursor (Enter does too). |
| Bluetooth | `r` | Looks for devices, or stops looking. |
| | `t` | Turns Bluetooth on and off. |
| | `i` | Types the device's new name; `l` goes to the Rename button. |
| Volume | `m` | Mutes the slider under the cursor. |
| Volume, Brightness | `0`, `1` … `9` | Sets the slider to its lowest (silence; the dimmest brightness, never dark), and 10 … 90 %. |
| Night light | `t` | Turns it on and off. |
| Removable drives | `u` | Unmounts the volume. |
| | `d` or `x` | Ejects the drive of the volume under the cursor. |
| | `D` or `X` | Ejects all *(twice)*. |
| Phone | `r` | Rings it. |
| | `u` | Sends files. |
| Color picker | `p` | Picks a colour from the screen. |
| Timer, Stopwatch | Space | Starts and pauses. |
| | `r` | Resets *(twice, with time on the clock)*. |
| | `a` | Takes a lap (stopwatch, while it runs). |
| Notes | Menu | Opens the cut, copy and paste menu. Every other key is the text's. |
| About | Enter | Opens the page of the link under the cursor. |

### Calendar

| Key | Does |
|---|---|
| `h` `l` | A day back, forward. |
| `j` `k` | A week forward, back. |
| `n` `p` | A month forward, back. |
| `t` | Back to today. |
| `y` (or Ctrl+C) | Copies the day as `YYYY-MM-DD`. |

### Volume

| Key | Does |
|---|---|
| `j` `k` | Makes the slider under the cursor quieter and louder. |
| Tab | Goes to the next slider. |

### Sleep timer

| Key | Does |
|---|---|
| Enter or `i` | Types in the *when* field. Enter there arms the timer. |
| `j` `k`, arrows | Pick the mode. |
| Enter | Arms. |
| Space, `p` | Pauses and resumes. |
| `+` `-` | Moves the deadline a minute. |
| `d`, Ctrl+D | The dry run: counts down for real, then only says what would have run. |
| `a` | Keeps the screen on while it counts. |
| Escape | Gives up on the countdown before it leaves the widget. |

### Pomodoro

| Key | Does |
|---|---|
| Space | Starts and pauses. |
| `n` | Goes to the next part. A skipped focus session doesn't count. |
| `r` | Starts the part over *(twice, while it runs or is paused)*. |

## Moving and resizing

Ctrl+`m` and Ctrl+`r` start the two modes for the widget you are in (or, in edit mode, the one
that is picked). Ctrl letters never collide with a widget's own keys. While a mode lasts the
widget gives up the keyboard, the grid shows, and the widget wears a veil with the mode's name
and its keys; the tips at the bottom say the same.

| Key | Does |
|---|---|
| Ctrl+`m` | Starts move mode. In move mode it ends it, and in resize mode it switches to moving. |
| Ctrl+`r` | The same for resize mode. |
| `h` `j` `k` `l` (or the arrows) | In move mode: moves the widget one cell that way, the others making room. In resize mode: pulls the side on that side out by one cell: `l` the right side, `h` the left, `j` the bottom, `k` the top. |
| Shift + `h` `j` `k` `l` (or Shift + the arrows) | In resize mode: pulls the opposite side in by one cell, so the edge still moves the key's way: Shift+`l` the left side, Shift+`h` the right, Shift+`j` the top, Shift+`k` the bottom. |
| Escape | Ends the mode. You are back in the widget (or, in edit mode, with the widget picked). |

A widget that can't grow the way you ask grows the other way instead. A size that leaves no room
for it is refused with a message, and a widget doesn't shrink below its smallest size. The tips
and the veil show the size after each step, for example `Volume 3×2`. Other keys do nothing in a
mode, so a stray letter can't reach the widget.

## In edit mode

![Edit mode. The quick tips at the bottom show the keys that work right now.](../images/edit-mode.png)

The quick tips along the bottom show the keys that work at the moment, and change as you go: with
a widget picked they list the move and resize modes, in the sidebar the row keys, in a text field Enter and
Escape. When nothing else is going on, it lists the starting points below.

Edit mode has two panes, as a terminal app has: the **widgets** and the **sidebar**. It starts on
the widgets. Tab (or Shift+Tab) goes from one to the other, and `h` `j` `k` `l` and the arrows
always move in the pane that has the keys. A widget that is *picked* is the one the keys act on.

| Key | Does |
|---|---|
| Tab, Shift+Tab | Goes to the other pane. In a widget's settings card, steps round its rows instead: only Escape leaves the card. |
| `[` `]` | The sidebar's previous and next tab (Widgets, Arrange, Colors, Style), with the keys on it. Not while a widget's settings cover the tabs. |
| `u` | Takes back the last change to the layout (see [Undo](#undo)). |
| Ctrl+E | Closes edit mode. |
| Escape, `q` | Lets go of the picked widget (and closes its settings card). With none picked, it ends edit mode. |

### On the widgets

| Key | Does |
|---|---|
| `h` `j` `k` `l`, the arrows | Pick the next widget that way. With none picked, the first press picks the one entered last, or the top-left one. |
| `f`, then a label | Picks that widget. While the labels are up, `f` cancels them and Backspace takes a typed letter back. |
| Click | Picks the widget and opens its settings. |
| Ctrl+`m` | [Move mode](#moving-and-resizing): `h` `j` `k` `l` move it one cell, the others making room. |
| Ctrl+`r` | [Resize mode](#moving-and-resizing): `h` `j` `k` `l` pull a side out, Shift pulls the opposite side in. |
| `o` | Change its shape. |
| `p` | Pin it, or unpin it. While it is pinned the tips offer only unpinning, picking another widget, its settings and removing it: it can't be sized or moved. |
| `x` (or Delete) | Remove it. `u` brings it back. |
| Enter, `s` | Show its settings, with the keys on the first row. |

A widget that can't grow the way you ask grows the other way instead. A size that leaves no room
for it is refused with a message. The status line shows the size after each step, for example
`Volume 3×2`.

### In the sidebar and in a widget's settings card

| Key | Does |
|---|---|
| `j` `k` | Move between rows. In the settings card Tab and Shift+Tab do too, going round from the last row to the first. |
| `g` `G` | The first and last row. |
| `h` `l` | Step a value, or flip a switch. |
| Enter, Space | Press, or start typing in a text field. In the settings card, toggle or type. |
| Backspace | Put a row back to its default. |
| `f` | Pick a widget. |

In a text field: Enter saves, Escape discards, and Tab leaves the field.

When you carry a widget with the pointer: a click or Enter places it, and Escape cancels. A
widget added from the Widgets tab with Enter goes where there is room and is in
[move mode](#moving-and-resizing) at once, so `h` `j` `k` `l` take it where you want it.

On the Widgets tab, the row of categories under **Add** is one stop: `h` `l` move between the
categories, and Enter or Space picks or unpicks the one under the cursor. `j` `k` skip the
widgets of unpicked categories.

## Adjusting a widget without edit mode

Press and hold a widget, without moving, and it opens on its own for adjusting, whatever else the
dashboard was doing: the labels, an entered or expanded widget, a tray menu, another widget being
adjusted all give way.

| Action | Does |
|---|---|
| Drag the widget | Moves it. |
| Drag an edge or corner | Resizes it. |
| Ctrl+`m`, Ctrl+`r` | [Move and resize mode](#moving-and-resizing), by keys. |
| The ◯ ▢ button, or `o` | Changes its shape. |
| The pin button, or `p` | Pins it, or unpins it. |
| The settings button, or `s` | Opens its settings. |
| The remove button, or `x` | Removes it. |
| `u` | Takes back the last change to the layout. |
| Escape, `q` | Done. |

This doesn't work in a standalone app, or in edit mode, where every widget is open already.

## Undo

`u` takes back the last change to the layout, one at a time, as far as fifty back: removing,
adding, moving and resizing (with the pointer or by keys), reshaping, pinning, arranging and
resetting. A whole move or resize mode is one change, and so is a row of **Arrange** and
**Shuffle** presses. Widget settings and the theme aren't part of it. `u` works on the bare
dashboard, in edit mode and on a widget opened for adjusting; inside a widget the letters are the
widget's own. Editing `config.kdl` by hand starts the history over.
