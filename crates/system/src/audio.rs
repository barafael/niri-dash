//! Volume and the mixer, from PipeWire; the sound devices, their ports and the cards' profiles,
//! from its PulseAudio server.

use crate::IconSrc;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub volume: f32,
    pub muted: bool,
    pub mic: Option<(f32, bool)>,
    pub sink_name: String,
    /// Output devices, to pick the default from.
    pub sinks: Vec<Sink>,
    /// Apps playing sound.
    pub streams: Vec<Stream>,
    /// Every output and input with its ports, and the cards they are on.
    pub devices: Devices,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sink {
    pub id: u32,
    pub name: String,
    pub default: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub id: u32,
    pub app: String,
    pub icon: IconSrc,
    pub volume: f32,
    pub muted: bool,
}

/// Which way sound goes through a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// A sink: speakers, headphones, a screen's HDMI.
    Output,

    /// A source: a microphone, a line in. Monitors of outputs are left out.
    Input,
}

/// The sound devices as KDE's audio settings show them: the outputs, the inputs, and the cards
/// whose profile decides which of them there are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Devices {
    pub outputs: Vec<Device>,
    pub inputs: Vec<Device>,
    pub cards: Vec<Card>,
}

impl Devices {
    pub fn of(&self, direction: Direction) -> &[Device] {
        match direction {
            Direction::Output => &self.outputs,
            Direction::Input => &self.inputs,
        }
    }

    pub fn of_mut(&mut self, direction: Direction) -> &mut Vec<Device> {
        match direction {
            Direction::Output => &mut self.outputs,
            Direction::Input => &mut self.inputs,
        }
    }

    /// What a command does to the devices, as the server would do it: for the simulated
    /// systems, which have no server. False if it named nothing there is.
    pub fn apply(&mut self, cmd: &Command) -> bool {
        let find = |list: &[Device], name: &str| list.iter().position(|d| d.name == name);
        match cmd {
            Command::SetDefault(direction, name) => {
                let list = self.of_mut(*direction);
                if find(list, name).is_none() {
                    return false;
                }
                for d in list {
                    d.default = d.name == *name;
                }
            }
            Command::SetDeviceVolume(direction, name, v) => {
                let list = self.of_mut(*direction);
                let Some(i) = find(list, name) else {
                    return false;
                };
                list[i].volume = v.clamp(0.0, 1.0);
            }
            Command::ToggleDeviceMute(direction, name) => {
                let list = self.of_mut(*direction);
                let Some(i) = find(list, name) else {
                    return false;
                };
                list[i].muted = !list[i].muted;
            }
            Command::SetPort(direction, name, port) => {
                let list = self.of_mut(*direction);
                let Some(i) = find(list, name) else {
                    return false;
                };
                let d = &mut list[i];
                let Some(kind) = d.ports.iter().find(|p| p.name == *port).map(|p| p.kind) else {
                    return false;
                };
                d.port = Some(port.clone());
                d.kind = kind;
            }
            Command::SetProfile(card, profile) => {
                let Some(c) = self.cards.iter_mut().find(|c| c.name == *card) else {
                    return false;
                };
                if !c.profiles.iter().any(|p| p.name == *profile) {
                    return false;
                }
                c.profile = profile.clone();
            }
            _ => return false,
        }
        true
    }

    /// A machine's worth of sound devices, for the simulated systems: speakers with a headphone
    /// jack, a screen over HDMI, Bluetooth earbuds, a microphone, and their three cards.
    pub fn demo() -> Self {
        let port = |name: &str, description: &str, kind, plugged| Port {
            name: name.into(),
            description: description.into(),
            kind,
            plugged,
        };
        let device = |name: &str, description: &str, kind, volume, ports: Vec<Port>| Device {
            name: name.into(),
            description: description.into(),
            kind,
            default: false,
            volume,
            muted: false,
            port: ports.first().map(|p| p.name.clone()),
            ports,
        };
        let profile = |name: &str, description: &str, outputs, inputs, available| Profile {
            name: name.into(),
            description: description.into(),
            outputs,
            inputs,
            available,
        };
        let off = profile("off", "Off", 0, 0, true);
        let mut speakers = device(
            DEMO_SPEAKERS,
            "Speakers",
            PortKind::Speaker,
            0.55,
            vec![
                port("speaker", "Speakers", PortKind::Speaker, Plugged::Unknown),
                port(
                    "headphones",
                    "Headphones",
                    PortKind::Headphones,
                    Plugged::No,
                ),
            ],
        );
        speakers.default = true;
        let mut mic = device(
            DEMO_MIC,
            "Built-in Microphone",
            PortKind::Mic,
            0.7,
            vec![
                port(
                    "internal-mic",
                    "Internal Microphone",
                    PortKind::Mic,
                    Plugged::Unknown,
                ),
                port(
                    "headset-mic",
                    "Headset Microphone",
                    PortKind::Headset,
                    Plugged::No,
                ),
            ],
        );
        mic.default = true;
        Self {
            outputs: vec![
                speakers,
                device(
                    DEMO_HDMI,
                    "HDMI (LG UltraFine)",
                    PortKind::Screen,
                    0.8,
                    vec![port(
                        "hdmi",
                        "HDMI / DisplayPort",
                        PortKind::Screen,
                        Plugged::Yes,
                    )],
                ),
                device(
                    DEMO_BUDS,
                    "Fairbuds",
                    PortKind::Headphones,
                    0.4,
                    vec![port(
                        "headphones",
                        "Headphones",
                        PortKind::Headphones,
                        Plugged::Yes,
                    )],
                ),
            ],
            inputs: vec![mic],
            cards: vec![
                Card {
                    name: "alsa_card.builtin".into(),
                    description: "Built-in Audio".into(),
                    profiles: vec![
                        profile("duplex", "Analog Stereo Duplex", 1, 1, true),
                        profile("output", "Analog Stereo Output", 1, 0, true),
                        profile("input", "Analog Stereo Input", 0, 1, true),
                        off.clone(),
                    ],
                    profile: "duplex".into(),
                },
                Card {
                    name: "alsa_card.hdmi".into(),
                    description: "HDMI Audio".into(),
                    profiles: vec![
                        profile("hdmi-stereo", "Digital Stereo (HDMI)", 1, 0, true),
                        profile("hdmi-surround", "Digital Surround 5.1 (HDMI)", 1, 0, true),
                        off.clone(),
                    ],
                    profile: "hdmi-stereo".into(),
                },
                Card {
                    name: DEMO_BUDS_CARD.into(),
                    description: "Fairbuds".into(),
                    profiles: vec![
                        profile("a2dp-sink", "High Fidelity Playback (A2DP)", 1, 0, true),
                        profile(
                            "headset-head-unit",
                            "Headset Head Unit (HSP/HFP)",
                            1,
                            1,
                            true,
                        ),
                        off,
                    ],
                    profile: "a2dp-sink".into(),
                },
            ],
        }
    }
}

/// The demo's devices by name: what the simulated systems' sinks are.
pub const DEMO_SPEAKERS: &str = "alsa_output.builtin.analog-stereo";
pub const DEMO_HDMI: &str = "alsa_output.hdmi.hdmi-stereo";
pub const DEMO_BUDS: &str = "bluez_output.fairbuds";
pub const DEMO_BUDS_CARD: &str = "bluez_card.fairbuds";
pub const DEMO_MIC: &str = "alsa_input.builtin.analog-stereo";

/// An output or an input.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    /// The server's name for it, which commands go by.
    pub name: String,

    /// What it is called ("Built-in Audio Analog Stereo").
    pub description: String,

    /// What it looks like: the kind of its port in use, or of the device.
    pub kind: PortKind,

    /// Sound goes here (or comes from here) unless an app says otherwise.
    pub default: bool,

    /// 0..1 as mixers show it (cubic), the loudest channel; above 1 when boosted.
    pub volume: f32,

    pub muted: bool,

    /// Where on the card the sound goes: speakers or the headphone jack, say.
    pub ports: Vec<Port>,

    /// The port in use, by name.
    pub port: Option<String>,
}

impl Device {
    /// The port in use.
    pub fn active_port(&self) -> Option<&Port> {
        let name = self.port.as_deref()?;
        self.ports.iter().find(|p| p.name == name)
    }
}

/// A connector of a device.
#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    pub name: String,
    pub description: String,
    pub kind: PortKind,
    pub plugged: Plugged,
}

/// What a port (or a device) is, as far as an icon goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PortKind {
    #[default]
    Speaker,
    Headphones,

    /// Headphones with a microphone.
    Headset,

    /// HDMI or DisplayPort: a screen's speakers.
    Screen,

    Mic,
    Line,
}

/// Whether something is plugged into a port. Many jacks can't tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Plugged {
    #[default]
    Unknown,
    Yes,
    No,
}

/// A sound card: its profile decides which outputs and inputs it has.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub name: String,
    pub description: String,
    pub profiles: Vec<Profile>,

    /// The profile in use, by name.
    pub profile: String,
}

/// A way to use a card ("Analog Stereo Duplex", "Off", a Bluetooth headset's "Headset").
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub name: String,
    pub description: String,
    pub outputs: u32,
    pub inputs: u32,

    /// Something is plugged in for it (an HDMI profile without a screen isn't).
    pub available: bool,
}

/// Streams and sinks are named by their PipeWire id; the devices and cards by their server name.
#[derive(Debug)]
pub enum Command {
    SetVolume(f32),
    SetMicVolume(f32),
    ToggleMute,
    ToggleMicMute,
    SetStreamVolume(u32, f32),
    ToggleStreamMute(u32),
    SetDefaultSink(u32),

    /// Make a device the default output or input.
    SetDefault(Direction, String),

    SetDeviceVolume(Direction, String, f32),
    ToggleDeviceMute(Direction, String),

    /// A device's port, by name.
    SetPort(Direction, String, String),

    /// A card's profile, by name.
    SetProfile(String, String),
}

#[derive(Debug)]
pub enum Event {
    State(State),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_of(d: &Devices, direction: Direction) -> Vec<&str> {
        d.of(direction)
            .iter()
            .filter(|x| x.default)
            .map(|x| x.name.as_str())
            .collect()
    }

    #[test]
    fn one_default_per_direction() {
        let mut d = Devices::demo();
        assert_eq!(default_of(&d, Direction::Output), [DEMO_SPEAKERS]);
        assert!(d.apply(&Command::SetDefault(Direction::Output, DEMO_HDMI.into())));
        assert_eq!(default_of(&d, Direction::Output), [DEMO_HDMI]);
        assert_eq!(default_of(&d, Direction::Input), [DEMO_MIC]);
        // A device that isn't there changes nothing.
        assert!(!d.apply(&Command::SetDefault(Direction::Output, "gone".into())));
        assert_eq!(default_of(&d, Direction::Output), [DEMO_HDMI]);
    }

    #[test]
    fn a_port_changes_what_the_device_looks_like() {
        let mut d = Devices::demo();
        let cmd = Command::SetPort(Direction::Output, DEMO_SPEAKERS.into(), "headphones".into());
        assert!(d.apply(&cmd));
        let speakers = &d.outputs[0];
        assert_eq!(speakers.active_port().unwrap().description, "Headphones");
        assert_eq!(speakers.kind, PortKind::Headphones);
        let bad = Command::SetPort(Direction::Output, DEMO_SPEAKERS.into(), "spdif".into());
        assert!(!d.apply(&bad));
    }

    #[test]
    fn volume_mute_and_profile() {
        let mut d = Devices::demo();
        d.apply(&Command::SetDeviceVolume(
            Direction::Input,
            DEMO_MIC.into(),
            1.4,
        ));
        d.apply(&Command::ToggleDeviceMute(
            Direction::Input,
            DEMO_MIC.into(),
        ));
        assert_eq!(d.inputs[0].volume, 1.0);
        assert!(d.inputs[0].muted);
        let cmd = Command::SetProfile(DEMO_BUDS_CARD.into(), "headset-head-unit".into());
        assert!(d.apply(&cmd));
        assert_eq!(d.cards[2].profile, "headset-head-unit");
        assert!(!d.apply(&Command::SetProfile(DEMO_BUDS_CARD.into(), "nope".into())));
    }
}
