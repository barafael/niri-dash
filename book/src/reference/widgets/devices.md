# Devices widgets

Radios and things plugged in.

## Wi-Fi {#wifi}

{{#include ../widgets.generated.md:wifi}}

## Bluetooth {#bluetooth}

{{#include ../widgets.generated.md:bluetooth}}

## Removable drives {#removable-drives}

{{#include ../widgets.generated.md:removable-drives}}

`d` or `x` ejects a drive: see [Keyboard](../keyboard.md#inside-a-widget).

## Phone {#phone}

{{#include ../widgets.generated.md:phone}}

Through KDE Connect.

## Audio devices {#audio-devices}

{{#include ../widgets.generated.md:audio-devices}}

Like the audio page of KDE's System Settings: the Output and Input tabs list every device, with a
dot on the default, its volume, and its ports when it has more than one (an unplugged jack is
greyed out). The Cards tab picks each sound card's profile, which decides what outputs and
inputs there are, such as turning on a headset's microphone. It goes through PipeWire's
PulseAudio server (`pactl`).

`o`, `i` and `c` switch the tabs, Enter makes a device the default or picks a port or a profile,
`m` mutes the device the cursor is in, and on a volume row `h` `l` and the digits set it: see
[Keyboard](../keyboard.md#inside-a-widget).
