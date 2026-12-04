//! The sources', the layout's and the theme's enums as the Slint ones, and back: `x_to_ui` and
//! `x_from_ui`.

use crate::layout;

use crate::theme;
use niri_dash_system::{audio, power, tray, weather};

pub(super) fn shape_to_ui(s: layout::Shape) -> crate::Shape {
    match s {
        layout::Shape::Rect => crate::Shape::Rect,
        layout::Shape::Round => crate::Shape::Round,
    }
}

pub(super) fn toggle_to_ui(t: tray::Toggle) -> crate::MenuToggle {
    match t {
        tray::Toggle::None => crate::MenuToggle::None,
        tray::Toggle::Check => crate::MenuToggle::Check,
        tray::Toggle::Radio => crate::MenuToggle::Radio,
    }
}

/// The Style tab's keys: the theme's style variables, mirrored as a Slint enum.
const STYLE_KEYS: [(theme::StyleVar, crate::StyleKey); 13] = [
    (theme::StyleVar::Radius, crate::StyleKey::Radius),
    (theme::StyleVar::Gap, crate::StyleKey::Gap),
    (theme::StyleVar::Padding, crate::StyleKey::Padding),
    (theme::StyleVar::BorderWidth, crate::StyleKey::BorderWidth),
    (theme::StyleVar::FontFamily, crate::StyleKey::FontFamily),
    (theme::StyleVar::FontSmall, crate::StyleKey::FontSmall),
    (theme::StyleVar::FontBody, crate::StyleKey::FontBody),
    (theme::StyleVar::FontTitle, crate::StyleKey::FontTitle),
    (
        theme::StyleVar::FontWeightDisplay,
        crate::StyleKey::FontWeightDisplay,
    ),
    (theme::StyleVar::Motion, crate::StyleKey::Motion),
    (theme::StyleVar::Glass, crate::StyleKey::Glass),
    (
        theme::StyleVar::BackdropOpacity,
        crate::StyleKey::BackdropOpacity,
    ),
    (theme::StyleVar::CardOpacity, crate::StyleKey::CardOpacity),
];

pub(super) fn style_var_to_ui(v: theme::StyleVar) -> crate::StyleKey {
    STYLE_KEYS
        .iter()
        .find(|(r, _)| *r == v)
        .map(|(_, k)| *k)
        .expect("every style variable has a key")
}

pub(super) fn style_var_from_ui(k: crate::StyleKey) -> theme::StyleVar {
    STYLE_KEYS
        .iter()
        .find(|(_, u)| *u == k)
        .map(|(r, _)| *r)
        .expect("every key is a style variable")
}

pub(super) fn profile_to_ui(p: power::Profile) -> crate::PowerProfile {
    match p {
        power::Profile::PowerSaver => crate::PowerProfile::PowerSaver,
        power::Profile::Balanced => crate::PowerProfile::Balanced,
        power::Profile::Performance => crate::PowerProfile::Performance,
    }
}

pub(super) fn profile_from_ui(p: crate::PowerProfile) -> power::Profile {
    match p {
        crate::PowerProfile::PowerSaver => power::Profile::PowerSaver,
        crate::PowerProfile::Balanced => power::Profile::Balanced,
        crate::PowerProfile::Performance => power::Profile::Performance,
    }
}

pub(super) fn weather_icon_to_ui(i: weather::Icon) -> crate::WeatherIcon {
    use weather::Icon;
    match i {
        Icon::Sun => crate::WeatherIcon::Sun,
        Icon::Moon => crate::WeatherIcon::Moon,
        Icon::CloudSun => crate::WeatherIcon::CloudSun,
        Icon::CloudMoon => crate::WeatherIcon::CloudMoon,
        Icon::Cloud => crate::WeatherIcon::Cloud,
        Icon::Fog => crate::WeatherIcon::Fog,
        Icon::Rain => crate::WeatherIcon::Rain,
        Icon::Snow => crate::WeatherIcon::Snow,
        Icon::Storm => crate::WeatherIcon::Storm,
    }
}

pub(super) fn character_to_ui(c: crate::mascots::Character) -> crate::Character {
    use crate::mascots::Character as C;
    match c {
        C::Schraubi => crate::Character::Schraubi,
        C::Zolli => crate::Character::Zolli,
        C::Verschnitti => crate::Character::Verschnitti,
        C::Cow => crate::Character::Cow,
    }
}

pub(super) fn outfit_to_ui(o: crate::mascots::Outfit) -> crate::Outfit {
    use crate::mascots::Outfit as O;
    match o {
        O::Plain => crate::Outfit::Plain,
        O::Helmet => crate::Outfit::Helmet,
        O::Vest => crate::Outfit::Vest,
        O::Beard => crate::Outfit::Beard,
        O::Shades => crate::Outfit::Shades,
        O::Tophat => crate::Outfit::Tophat,
        O::Party => crate::Outfit::Party,
    }
}

pub(super) fn device_kind_to_ui(k: power::DeviceKind) -> crate::DeviceKind {
    use power::DeviceKind as K;
    match k {
        K::Mouse => crate::DeviceKind::Mouse,
        K::Keyboard => crate::DeviceKind::Keyboard,
        K::Headphones => crate::DeviceKind::Headphones,
        K::Gamepad => crate::DeviceKind::Gamepad,
        K::Phone => crate::DeviceKind::Phone,
        K::Other => crate::DeviceKind::Other,
    }
}

pub(super) fn direction_to_ui(d: audio::Direction) -> crate::AudioDirection {
    match d {
        audio::Direction::Output => crate::AudioDirection::Output,
        audio::Direction::Input => crate::AudioDirection::Input,
    }
}

pub(super) fn direction_from_ui(d: crate::AudioDirection) -> audio::Direction {
    match d {
        crate::AudioDirection::Output => audio::Direction::Output,
        crate::AudioDirection::Input => audio::Direction::Input,
    }
}

pub(super) fn port_kind_to_ui(k: audio::PortKind) -> crate::AudioIcon {
    use audio::PortKind as K;
    match k {
        K::Speaker => crate::AudioIcon::Speaker,
        K::Headphones => crate::AudioIcon::Headphones,
        K::Headset => crate::AudioIcon::Headset,
        K::Screen => crate::AudioIcon::Screen,
        K::Mic => crate::AudioIcon::Mic,
        K::Line => crate::AudioIcon::Line,
    }
}
