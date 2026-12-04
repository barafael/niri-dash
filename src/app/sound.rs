//! The audio devices widget: the outputs, the inputs and the cards as the rows of its tabs, and
//! what its rows do.

use super::{
    App,
    enums::{direction_from_ui, direction_to_ui, port_kind_to_ui},
    held, set_if_changed,
};
use crate::{AudioDevices as UiDevices, AudioRow, AudioRowKind, Dash};
use niri_dash_system::{
    Tell,
    audio::{Card, Command, Device, Devices, Direction, Plugged},
};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc};
use web_time::Instant;

#[derive(Default)]
pub(super) struct Sound {
    outputs: Rc<VecModel<AudioRow>>,
    inputs: Rc<VecModel<AudioRow>>,
    cards: Rc<VecModel<AudioRow>>,

    /// The device whose volume was last dragged, and when: the server's reports lag behind the
    /// slider, and would pull it back meanwhile.
    touched: RefCell<Option<(Direction, String, Instant)>>,
}

/// Marks the first and the last of each run of choices (ports, profiles), for their corners.
fn mark_runs(rows: &mut [AudioRow]) {
    let choice = |r: &AudioRow| matches!(r.kind, AudioRowKind::Port | AudioRowKind::Profile);
    for i in 0..rows.len() {
        if !choice(&rows[i]) {
            continue;
        }
        rows[i].first = i == 0 || !choice(&rows[i - 1]);
        rows[i].last = i + 1 == rows.len() || !choice(&rows[i + 1]);
    }
}

/// A tab of devices: each one, its volume, and its ports when it has a choice of them.
fn device_rows(devices: &[Device], direction: Direction) -> Vec<AudioRow> {
    let dir = direction_to_ui(direction);
    let mut rows = Vec::new();
    for d in devices {
        let base = AudioRow {
            direction: dir,
            target: d.name.as_str().into(),
            label: d.description.as_str().into(),
            icon: port_kind_to_ui(d.kind),
            volume: d.volume,
            muted: d.muted,
            ..Default::default()
        };
        let choice = d.ports.len() > 1;
        rows.push(AudioRow {
            kind: AudioRowKind::Device,
            on: d.default,
            // The port in use, unless the ports are listed below anyway.
            detail: if choice {
                Default::default()
            } else {
                d.active_port()
                    .map(|p| p.description.as_str())
                    .unwrap_or_default()
                    .into()
            },
            ..base.clone()
        });
        rows.push(AudioRow {
            kind: AudioRowKind::Level,
            ..base.clone()
        });
        if choice {
            for p in &d.ports {
                rows.push(AudioRow {
                    kind: AudioRowKind::Port,
                    icon: port_kind_to_ui(p.kind),
                    label: p.description.as_str().into(),
                    value: p.name.as_str().into(),
                    on: d.port.as_deref() == Some(p.name.as_str()),
                    unavailable: p.plugged == Plugged::No,
                    detail: if p.plugged == Plugged::No {
                        "unplugged".into()
                    } else {
                        Default::default()
                    },
                    ..base.clone()
                });
            }
        }
    }
    mark_runs(&mut rows);
    rows
}

/// The cards tab: each card, and the profiles it can use now (and the one it uses).
fn card_rows(cards: &[Card]) -> Vec<AudioRow> {
    let mut rows = Vec::new();
    for c in cards {
        let base = AudioRow {
            target: c.name.as_str().into(),
            ..Default::default()
        };
        rows.push(AudioRow {
            kind: AudioRowKind::Card,
            label: c.description.as_str().into(),
            ..base.clone()
        });
        // An HDMI card lists a dozen profiles for screens that aren't there.
        for p in c
            .profiles
            .iter()
            .filter(|p| p.available || p.name == c.profile)
        {
            rows.push(AudioRow {
                kind: AudioRowKind::Profile,
                label: p.description.as_str().into(),
                value: p.name.as_str().into(),
                on: p.name == c.profile,
                ..base.clone()
            });
        }
    }
    mark_runs(&mut rows);
    rows
}

impl App {
    pub(super) fn show_sound(&self, devices: &Devices) {
        let touched = self
            .sound
            .touched
            .borrow()
            .as_ref()
            .filter(|(_, _, at)| held(*at))
            .map(|(d, name, _)| (direction_to_ui(*d), name.clone()));
        let sound = &self.sound;
        for (direction, model) in [
            (Direction::Output, &sound.outputs),
            (Direction::Input, &sound.inputs),
        ] {
            let mut rows = device_rows(devices.of(direction), direction);
            // The slider being dragged keeps its own value.
            if let Some((dir, name)) = &touched {
                for r in rows.iter_mut().filter(|r| {
                    r.kind == AudioRowKind::Level && r.direction == *dir && r.target == name
                }) {
                    if let Some(old) = model.iter().find(|o| {
                        o.kind == r.kind && o.direction == r.direction && o.target == r.target
                    }) {
                        r.volume = old.volume;
                    }
                }
            }
            set_if_changed(model, rows, |a, b| a == b);
        }
        set_if_changed(&sound.cards, card_rows(&devices.cards), |a, b| a == b);
    }
}

pub(super) fn wire(app: &Rc<App>, ui: &Dash) {
    let d = ui.global::<UiDevices>();
    d.set_outputs(ModelRc::from(app.sound.outputs.clone()));
    d.set_inputs(ModelRc::from(app.sound.inputs.clone()));
    d.set_cards(ModelRc::from(app.sound.cards.clone()));
    let a = app.clone();
    d.on_set_default(move |dir, name| {
        a.tx.tell(Command::SetDefault(direction_from_ui(dir), name.into()));
    });
    let a = app.clone();
    d.on_set_volume(move |dir, name, v| {
        let direction = direction_from_ui(dir);
        *a.sound.touched.borrow_mut() = Some((direction, name.to_string(), Instant::now()));
        a.tx.tell(Command::SetDeviceVolume(direction, name.into(), v));
    });
    let a = app.clone();
    d.on_toggle_mute(move |dir, name| {
        a.tx.tell(Command::ToggleDeviceMute(
            direction_from_ui(dir),
            name.into(),
        ));
    });
    let a = app.clone();
    d.on_set_port(move |dir, name, port| {
        a.tx.tell(Command::SetPort(
            direction_from_ui(dir),
            name.into(),
            port.into(),
        ));
    });
    let a = app.clone();
    d.on_set_profile(move |card, profile| {
        a.tx.tell(Command::SetProfile(card.into(), profile.into()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(rows: &[AudioRow]) -> Vec<AudioRowKind> {
        rows.iter().map(|r| r.kind).collect()
    }

    #[test]
    fn a_device_lists_its_ports_only_when_there_is_a_choice() {
        let devices = Devices::demo();
        let rows = device_rows(&devices.outputs, Direction::Output);
        use AudioRowKind::*;
        // Speakers with a headphone jack, then HDMI and the earbuds with one port each.
        assert_eq!(
            kinds(&rows),
            [Device, Level, Port, Port, Device, Level, Device, Level]
        );
        assert!(rows[0].on);
        assert_eq!(rows[0].detail, "");
        assert!(rows[2].on && rows[2].first && !rows[2].last);
        assert!(rows[3].unavailable && rows[3].last);
        assert_eq!(rows[3].detail, "unplugged");
        // One port: said under the name.
        assert_eq!(rows[4].detail, "HDMI / DisplayPort");
    }

    #[test]
    fn cards_hide_profiles_they_cant_use() {
        let mut devices = Devices::demo();
        devices.cards[1].profiles[1].available = false;
        let rows = card_rows(&devices.cards[1..2]);
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["HDMI Audio", "Digital Stereo (HDMI)", "Off"]);
        assert_eq!(rows[0].kind, AudioRowKind::Card);
        assert!(rows[1].on && rows[1].first);
        assert!(rows[2].last);
        // Unless it is the one in use.
        devices.cards[1].profile = "hdmi-surround".into();
        assert_eq!(card_rows(&devices.cards[1..2]).len(), 4);
    }
}
