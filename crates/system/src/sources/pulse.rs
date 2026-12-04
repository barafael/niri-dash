//! The sound devices from PipeWire's PulseAudio server (`pactl --format=json`): outputs, inputs,
//! their ports and the cards' profiles, which `wpctl` doesn't show by name. The devices are
//! named the server's way, and `pactl` changes them by that name.

use super::{CmdError, run};
use crate::audio::{Card, Device, Devices, Direction, Plugged, Port, PortKind, Profile};
use serde::Deserialize;
use std::collections::HashMap;

/// One device of `pactl -f json list`: a sink or a source.
#[derive(Deserialize)]
struct RawDevice {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    mute: bool,
    /// Channel name to its volume.
    #[serde(default)]
    volume: HashMap<String, RawVolume>,
    #[serde(default)]
    ports: Vec<RawPort>,
    #[serde(default)]
    active_port: Option<String>,
    #[serde(default)]
    properties: HashMap<String, String>,
}

#[derive(Deserialize)]
struct RawVolume {
    /// 65536 is 100 %, and a boosted device goes past it: not a u16.
    value: u32,
}

#[derive(Deserialize)]
struct RawPort {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    availability: String,
}

#[derive(Deserialize)]
struct RawCard {
    name: String,
    #[serde(default)]
    properties: HashMap<String, String>,
    #[serde(default)]
    profiles: HashMap<String, RawProfile>,
    #[serde(default)]
    active_profile: String,
}

#[derive(Deserialize)]
struct RawProfile {
    #[serde(default)]
    description: String,
    #[serde(default)]
    sinks: u32,
    #[serde(default)]
    sources: u32,
    #[serde(default)]
    priority: u32,
    #[serde(default = "yes")]
    available: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct RawList {
    #[serde(default)]
    sinks: Vec<RawDevice>,
    #[serde(default)]
    sources: Vec<RawDevice>,
    #[serde(default)]
    cards: Vec<RawCard>,
}

/// `pactl -f json info`: what the defaults are.
#[derive(Deserialize, Default)]
struct RawInfo {
    #[serde(default)]
    default_sink_name: String,
    #[serde(default)]
    default_source_name: String,
}

const FULL_VOLUME: f32 = 65536.0;

/// A port's `type`, for an output or an input. Unknown kinds are speakers or microphones.
fn port_kind(kind: &str, direction: Direction) -> PortKind {
    match kind {
        "Headphones" => PortKind::Headphones,
        "Headset" | "Handset" | "Handsfree" | "Earpiece" => PortKind::Headset,
        "HDMI" | "TV" | "Video" => PortKind::Screen,
        "Line" | "Aux" | "SPDIF" | "Analog" => PortKind::Line,
        "Mic" => PortKind::Mic,
        _ => match direction {
            Direction::Output => PortKind::Speaker,
            Direction::Input => PortKind::Mic,
        },
    }
}

/// A device's own kind, without a port that says: Bluetooth audio is mostly worn.
fn device_kind(props: &HashMap<String, String>, direction: Direction) -> PortKind {
    let form = props.get("device.form_factor").map(String::as_str);
    match form {
        Some("headphones") => PortKind::Headphones,
        Some("headset" | "hands-free" | "handset") => PortKind::Headset,
        Some("tv") => PortKind::Screen,
        Some("microphone" | "webcam") => PortKind::Mic,
        _ if props.get("device.bus").map(String::as_str) == Some("bluetooth") => match direction {
            Direction::Output => PortKind::Headphones,
            Direction::Input => PortKind::Headset,
        },
        _ => port_kind("", direction),
    }
}

fn device(raw: RawDevice, direction: Direction, default: &str) -> Device {
    let ports: Vec<Port> = raw
        .ports
        .into_iter()
        .map(|p| Port {
            kind: port_kind(&p.kind, direction),
            plugged: match p.availability.as_str() {
                "available" => Plugged::Yes,
                "not available" => Plugged::No,
                _ => Plugged::Unknown,
            },
            description: if p.description.is_empty() {
                p.name.clone()
            } else {
                p.description
            },
            name: p.name,
        })
        .collect();
    let port = raw.active_port.filter(|p| !p.is_empty());
    let kind = port
        .as_deref()
        .and_then(|name| ports.iter().find(|p| p.name == name))
        .map(|p| p.kind)
        .filter(|&k| k != port_kind("", direction))
        .unwrap_or_else(|| device_kind(&raw.properties, direction));
    let loudest = raw.volume.values().map(|v| v.value).max().unwrap_or(0);
    Device {
        default: raw.name == default,
        description: if raw.description.is_empty() {
            raw.name.clone()
        } else {
            raw.description
        },
        name: raw.name,
        kind,
        volume: loudest as f32 / FULL_VOLUME,
        muted: raw.mute,
        ports,
        port,
    }
}

fn card(raw: RawCard) -> Card {
    let mut profiles: Vec<(u32, Profile)> = raw
        .profiles
        .into_iter()
        .map(|(name, p)| {
            (
                p.priority,
                Profile {
                    description: if p.description.is_empty() {
                        name.clone()
                    } else {
                        p.description
                    },
                    name,
                    outputs: p.sinks,
                    inputs: p.sources,
                    available: p.available,
                },
            )
        })
        .collect();
    // The best first, as the server ranks them; "Off" is last.
    profiles.sort_by(|(a, pa), (b, pb)| b.cmp(a).then_with(|| pa.name.cmp(&pb.name)));
    let props = &raw.properties;
    Card {
        description: ["device.description", "device.nick", "alsa.card_name"]
            .into_iter()
            .find_map(|k| props.get(k).filter(|s| !s.is_empty()))
            .cloned()
            .unwrap_or_else(|| raw.name.clone()),
        name: raw.name,
        profiles: profiles.into_iter().map(|(_, p)| p).collect(),
        profile: raw.active_profile,
    }
}

/// Parse `pactl -f json list` and `pactl -f json info`.
pub fn parse(list: &str, info: &str) -> Result<Devices, serde_json::Error> {
    let list: RawList = serde_json::from_str(list)?;
    let info: RawInfo = serde_json::from_str(info)?;
    let outputs = list
        .sinks
        .into_iter()
        .map(|d| device(d, Direction::Output, &info.default_sink_name))
        .collect();
    // A monitor is what an output plays, as an input: a recorder's business, not a device.
    let inputs = list
        .sources
        .into_iter()
        .filter(|d| d.properties.get("device.class").map(String::as_str) != Some("monitor"))
        .map(|d| device(d, Direction::Input, &info.default_source_name))
        .collect();
    let cards = list.cards.into_iter().map(card).collect();
    Ok(Devices {
        outputs,
        inputs,
        cards,
    })
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Cmd(#[from] CmdError),
    #[error("reading pactl's JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// The devices as the server has them now.
pub async fn devices() -> Result<Devices, Error> {
    let list = run("pactl", &["--format=json", "list"]).await?;
    let info = run("pactl", &["--format=json", "info"]).await?;
    Ok(parse(&list, &info)?)
}

/// `pactl`'s word for a device of this direction, in its commands (`set-sink-port`).
fn noun(direction: Direction) -> &'static str {
    match direction {
        Direction::Output => "sink",
        Direction::Input => "source",
    }
}

async fn pactl(args: &[&str]) -> Result<(), CmdError> {
    run("pactl", args).await.map(|_| ())
}

pub async fn set_default(direction: Direction, device: &str) -> Result<(), CmdError> {
    pactl(&[&format!("set-default-{}", noun(direction)), device]).await
}

/// `volume` as mixers show it, 0..1.
pub async fn set_volume(direction: Direction, device: &str, volume: f32) -> Result<(), CmdError> {
    let percent = format!("{:.1}%", volume.clamp(0.0, 1.0) * 100.0);
    pactl(&[&format!("set-{}-volume", noun(direction)), device, &percent]).await
}

pub async fn toggle_mute(direction: Direction, device: &str) -> Result<(), CmdError> {
    pactl(&[&format!("set-{}-mute", noun(direction)), device, "toggle"]).await
}

pub async fn set_port(direction: Direction, device: &str, port: &str) -> Result<(), CmdError> {
    pactl(&[&format!("set-{}-port", noun(direction)), device, port]).await
}

pub async fn set_profile(card: &str, profile: &str) -> Result<(), CmdError> {
    pactl(&["set-card-profile", card, profile]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cut down from a laptop's `pactl -f json list`: an analog card playing on its speakers,
    /// with a headphone jack and a microphone, a Bluetooth headset, and an HDMI card with no
    /// screen.
    const LIST: &str = r#"{
      "modules": [],
      "sinks": [
        {"index": 53, "name": "alsa_output.pci-0000_c1_00.6.analog-stereo",
         "description": "Ryzen HD Audio Controller Analog Stereo", "mute": false,
         "volume": {"front-left": {"value": 19658, "value_percent": "30%"},
                    "front-right": {"value": 32768, "value_percent": "50%"}},
         "ports": [
           {"name": "analog-output-speaker", "description": "Speakers", "type": "Speaker",
            "availability": "availability unknown"},
           {"name": "analog-output-headphones", "description": "Headphones",
            "type": "Headphones", "availability": "not available"}],
         "active_port": "analog-output-speaker",
         "properties": {"device.bus": "pci"}},
        {"index": 70, "name": "bluez_output.AA_BB.1", "description": "Fairbuds",
         "mute": true, "volume": {"mono": {"value": 65536}}, "ports": [
           {"name": "headset-output", "description": "Headset", "type": "Headset",
            "availability": "available"}],
         "active_port": "headset-output",
         "properties": {"device.bus": "bluetooth"}}
      ],
      "sources": [
        {"index": 54, "name": "alsa_output.pci-0000_c1_00.6.analog-stereo.monitor",
         "description": "Monitor of Ryzen HD Audio Controller Analog Stereo", "mute": false,
         "volume": {"front-left": {"value": 65536}}, "ports": [], "active_port": null,
         "properties": {"device.class": "monitor"}},
        {"index": 55, "name": "alsa_input.pci-0000_c1_00.6.analog-stereo",
         "description": "Ryzen HD Audio Controller Analog Stereo", "mute": true,
         "volume": {"front-left": {"value": 45875}}, "ports": [
           {"name": "analog-input-mic", "description": "Microphone", "type": "Mic",
            "availability": "availability unknown"}],
         "active_port": "analog-input-mic", "properties": {"device.class": "sound"}}
      ],
      "cards": [
        {"index": 43, "name": "alsa_card.pci-0000_c1_00.1",
         "properties": {"device.description": "Radeon High Definition Audio Controller"},
         "profiles": {
           "off": {"description": "Off", "sinks": 0, "sources": 0, "priority": 0,
                   "available": true},
           "output:hdmi-stereo": {"description": "Digital Stereo (HDMI) Output", "sinks": 1,
                   "sources": 0, "priority": 5900, "available": false},
           "pro-audio": {"description": "Pro Audio", "sinks": 3, "sources": 0, "priority": 1,
                   "available": true}},
         "active_profile": "off", "ports": {}},
        {"index": 44, "name": "alsa_card.pci-0000_c1_00.6",
         "properties": {"device.description": "Ryzen HD Audio Controller"},
         "profiles": {
           "output:analog-stereo": {"description": "Analog Stereo Output", "sinks": 1,
                   "sources": 0, "priority": 6500, "available": true},
           "output:analog-stereo+input:analog-stereo": {"description": "Analog Stereo Duplex",
                   "sinks": 1, "sources": 1, "priority": 6565, "available": true},
           "off": {"description": "Off", "sinks": 0, "sources": 0, "priority": 0,
                   "available": true}},
         "active_profile": "output:analog-stereo+input:analog-stereo"}
      ]
    }"#;

    const INFO: &str = r#"{"server_name": "PulseAudio (on PipeWire 1.6.9)",
      "default_sink_name": "bluez_output.AA_BB.1",
      "default_source_name": "alsa_input.pci-0000_c1_00.6.analog-stereo"}"#;

    #[test]
    fn outputs_with_their_ports_and_the_default() {
        let d = parse(LIST, INFO).unwrap();
        let [speakers, buds] = &d.outputs[..] else {
            panic!("two outputs: {:?}", d.outputs);
        };
        assert_eq!(
            speakers.description,
            "Ryzen HD Audio Controller Analog Stereo"
        );
        assert!(!speakers.default);
        // The louder channel.
        assert_eq!(speakers.volume, 0.5);
        assert_eq!(speakers.kind, PortKind::Speaker);
        assert_eq!(speakers.ports.len(), 2);
        assert_eq!(speakers.ports[1].kind, PortKind::Headphones);
        assert_eq!(speakers.ports[1].plugged, Plugged::No);
        assert_eq!(speakers.active_port().unwrap().description, "Speakers");
        assert!(buds.default);
        assert!(buds.muted);
        assert_eq!(buds.volume, 1.0);
        assert_eq!(buds.kind, PortKind::Headset);
    }

    #[test]
    fn inputs_leave_out_the_monitors() {
        let d = parse(LIST, INFO).unwrap();
        let [mic] = &d.inputs[..] else {
            panic!("one input: {:?}", d.inputs);
        };
        assert!(mic.default);
        assert!(mic.muted);
        assert_eq!(mic.kind, PortKind::Mic);
        assert!((mic.volume - 0.7).abs() < 1e-3);
    }

    #[test]
    fn cards_rank_their_profiles() {
        let d = parse(LIST, INFO).unwrap();
        let [hdmi, analog] = &d.cards[..] else {
            panic!("two cards: {:?}", d.cards);
        };
        assert_eq!(hdmi.description, "Radeon High Definition Audio Controller");
        assert_eq!(hdmi.profile, "off");
        let names: Vec<&str> = hdmi.profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["output:hdmi-stereo", "pro-audio", "off"]);
        assert!(!hdmi.profiles[0].available);
        assert_eq!(analog.profiles[0].description, "Analog Stereo Duplex");
        assert_eq!(
            (analog.profiles[0].outputs, analog.profiles[0].inputs),
            (1, 1)
        );
    }

    /// Without a default (no server info), nothing is the default rather than the parse failing.
    #[test]
    fn no_default() {
        let d = parse(LIST, "{}").unwrap();
        assert!(d.outputs.iter().chain(&d.inputs).all(|x| !x.default));
    }

    #[test]
    fn kinds_by_port_and_by_device() {
        assert_eq!(port_kind("HDMI", Direction::Output), PortKind::Screen);
        assert_eq!(port_kind("Unknown", Direction::Input), PortKind::Mic);
        let bt = HashMap::from([("device.bus".to_string(), "bluetooth".to_string())]);
        assert_eq!(device_kind(&bt, Direction::Output), PortKind::Headphones);
        assert_eq!(
            device_kind(&HashMap::new(), Direction::Output),
            PortKind::Speaker
        );
    }
}
