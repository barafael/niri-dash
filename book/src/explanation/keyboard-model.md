# The keyboard model

niri-dash is made to be used without the mouse, and its keys follow one idea: you are always at
one *level*, the keys mean what the level says, and Escape goes up one.

## Three levels

| Level | You are | Keys are about |
|---|---|---|
| The dashboard | Looking at all the widgets. | Choosing a widget. |
| A widget | Inside one widget. | Moving within it and acting on it. |
| A text field, a card, a menu | Inside something in a widget. | Typing, or choosing. |

Escape leaves a level, and so does `q`, as in most terminal programs. On the dashboard itself,
Escape puts the dashboard away. That is why the same key gets you out of a text field, out of a
widget and out of the dashboard, one press each. Held down, Escape stops at the dashboard: a
repeat never puts it away, so leaning on the key is safe.

```mermaid
stateDiagram-v2
    direction LR
    [*] --> Dashboard: show
    Dashboard --> Widget: f, then a label
    Dashboard --> Widget: h j k l
    Widget --> Inside: Enter in a text field, or s
    Inside --> Widget: Escape or q
    Widget --> Dashboard: Escape or q
    Widget --> Move: Ctrl+M
    Widget --> Resize: Ctrl+R
    Move --> Resize: Ctrl+R
    Resize --> Move: Ctrl+M
    Move --> Widget: Escape or q
    Resize --> Widget: Escape or q
    Dashboard --> [*]: Escape or q
```

## Choosing a widget by typing its name

With dozens of widgets, arrow keys across a grid are slow, and the grid changes whenever you
rearrange it. So the way to a widget is by name: `f` puts a label on every widget, and you type
the label. Position only says where `h` `j` `k` `l` start: from the bare dashboard they go into
the widget you were in last, or the top-left one, so something always takes the keys.

A label is the start of the widget's name, as short as the other widgets on the dashboard allow:
`v` is volume, and `ca` is the calendar. Which letters are enough depends on what else is there: a
calendar next to a clock and a clipboard still gets `ca`, while those two become `clo` and `cli`.
If one widget's whole name starts another's, a number sets it apart. Two-word names go by the first
word's initial: `cs` for claude-sessions, `sm` for system-monitor.

Three properties follow from that rule:

- A label doesn't depend on where the widget is, so you can learn it once and move widgets around.
- Labels get longer only when you add widgets with similar names, and then only for those.
- No label is the start of another, so a label never needs a confirming key: the last letter
  that makes it unique goes into the widget.

The labels come from the widget's name in `config.kdl`, not its title. That is the reason for the
two-word rule: the name is `claude-sessions`, and the key is `cs`. A widget can also be given a label of its
own with `hint="…"` in `config.kdl` ([Config](../reference/config.md)); the others then keep clear
of it.

## Edit mode: two panes

Edit mode is laid out like a terminal app with two panes: the widgets and the sidebar. One of them
has the keys, Tab goes to the other, and `h` `j` `k` `l` always move in the one that has them:
from widget to widget on the left, from row to row in the sidebar. `[` and `]` switch the
sidebar's tabs, as they step through things in vim. No letter changes its meaning with the pane:
`s` opens a widget's settings in edit mode just as it does inside a widget, and `x` removes the
widget only from the widgets pane. The quick tips along the bottom of the screen always list the
keys that work in the pane you are in.

## Modes: moving and resizing

Moving and resizing a widget are modes, entered with Ctrl+`m` and Ctrl+`r`. A mode takes
`h`, `j`, `k`, `l` (or the arrows) away from whatever they meant, so they can act on the widget as
a whole: in move mode they push it a cell, in resize mode they pull the side they point to
outwards, and with Shift the opposite side inwards, so an edge always moves the way the key points. Ctrl is what keeps the modes out of a widget's way: inside a
widget every plain letter is the widget's own (`m` mutes the volume, `r` restarts the
Pomodoro), but no widget uses Ctrl+`m` or Ctrl+`r`.

A mode is also a level, and Escape leaves it first. While one lasts the keyboard belongs to the
mode, which is why other keys do nothing: there is no way to press `d` and close a window by
mistake while arranging.

The state of the keys has to be visible, since a mode you can't see is a trap. Two places show it:
the quick tips along the bottom of the screen list the keys that work right now in every state
(from the idle dashboard to a mode), and the widget in hand wears a slightly transparent veil
with the mode's name, its keys and its size.

## Moving between widgets without going out

Ctrl+`h`/`j`/`k`/`l` (or Shift with them) goes to the neighbouring widget, in the direction you
press. Here position matters, but only between widgets that are already next to one another.

## Inside a widget

Inside, the keys are the same four everywhere (`h`, `j`, `k`, `l`, with Tab, Enter and Space), and
what they mean follows what the widget is: down a list, along a slider, across a calendar.
Ctrl+`d` and Ctrl+`u` go half a view down and up a long list. A
widget adds letters for its own actions (`d` to close a window, `t` to switch a radio, `x` to
eject a drive).

The same letter can mean different things in different widgets: `r` rescans Wi-Fi, rings a phone
and resets a timer. Where letters do the same kind of thing they are the same: `d` or `x` removes
the item under the cursor in every list, and `D` or `X` removes all of them. So no key is hidden. Each widget keeps one list of its keys, what they do,
and whether each does anything where the cursor is; the quick tips show that list, and a letter
reaches the widget only if the list has it. The tips are always under the grid, so entering a
widget moves nothing; a widget that has the screen to itself shows them under its own content.

## Taking things back

A single key is quick, and so is a stray one. Two rules keep that from costing anything. A change
to the layout can be taken back: `u` undoes the last one, as in vim, however it was made. What
can't be taken back (clearing every notification, ejecting every drive, resetting a running
timer) waits for its key a second time, and until then the tip says *again*. Any other key lets
it go.

Reference: [Keyboard](../reference/keyboard.md).
