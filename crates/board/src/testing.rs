//! A small set of tiles for the board's own tests: a few dashboard widgets, and machines whose
//! footprints aren't rectangles.

use crate::{Footprint, KindInfo, Tile};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Clock,
    Calendar,
    Weather,
    Wifi,
    Bluetooth,
    Notes,
    Volume,
    /// An L: `X..` over `XXX`.
    Ell,
    /// Three in a row.
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Time,
    Net,
    Misc,
    Floor,
}

const fn sized(
    title: &'static str,
    hint: &'static str,
    size: (i32, i32),
    group: Group,
    round: bool,
) -> KindInfo<Kind> {
    KindInfo {
        title,
        hint,
        description: "",
        default_size: size,
        min_size: (1, 1),
        max_size: (size.0 * 2, size.1 * 2),
        group,
        can_be_round: round,
        starts_round: false,
        settings: &[],
        icon: "",
        footprint: Footprint::Sized,
    }
}

const fn fixed(
    title: &'static str,
    hint: &'static str,
    rows: &'static [&'static str],
    size: (i32, i32),
) -> KindInfo<Kind> {
    KindInfo {
        title,
        hint,
        description: "",
        default_size: size,
        min_size: size,
        max_size: size,
        group: Group::Floor,
        can_be_round: false,
        starts_round: false,
        settings: &[],
        icon: "",
        footprint: Footprint::Fixed(rows),
    }
}

impl Tile for Kind {
    type Group = Group;
    type Opt = ();
    type Settings = ();

    const ALL: &'static [Kind] = &[
        Kind::Clock,
        Kind::Calendar,
        Kind::Weather,
        Kind::Wifi,
        Kind::Bluetooth,
        Kind::Notes,
        Kind::Volume,
        Kind::Ell,
        Kind::Bar,
    ];

    const AFFINITIES: &'static [(&'static [Kind], f32)] = &[
        (&[Kind::Wifi, Kind::Bluetooth], 1.0),
        (&[Kind::Clock, Kind::Calendar, Kind::Weather], 0.8),
        (&[Kind::Clock, Kind::Weather], -0.5),
    ];

    fn info(self) -> &'static KindInfo<Kind> {
        match self {
            Kind::Clock => const { &sized("Clock", "cl", (4, 2), Group::Time, true) },
            Kind::Calendar => const { &sized("Calendar", "ca", (4, 4), Group::Time, true) },
            Kind::Weather => const { &sized("Weather", "we", (3, 2), Group::Time, true) },
            Kind::Wifi => const { &sized("Wi-Fi", "wf", (3, 3), Group::Net, false) },
            Kind::Bluetooth => const { &sized("Bluetooth", "bt", (3, 3), Group::Net, false) },
            Kind::Notes => const { &sized("Notes", "nt", (3, 3), Group::Misc, false) },
            Kind::Volume => const { &sized("Volume", "vo", (2, 2), Group::Misc, true) },
            Kind::Ell => const { &fixed("Ell", "el", &["X..", "XXX"], (3, 2)) },
            Kind::Bar => const { &fixed("Bar", "ba", &["XXX"], (3, 1)) },
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Clock => "clock",
            Kind::Calendar => "calendar",
            Kind::Weather => "weather",
            Kind::Wifi => "wifi",
            Kind::Bluetooth => "bluetooth",
            Kind::Notes => "notes",
            Kind::Volume => "volume",
            Kind::Ell => "ell",
            Kind::Bar => "bar",
        }
    }
}

#[test]
fn the_test_kinds_are_sound() {
    assert_eq!(crate::check_kinds::<Kind>(), Vec::<String>::new());
}
