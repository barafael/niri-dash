//! What the board asks of an app's tiles: the closed set of kinds the app defines ([`Tile`]), and
//! the fixed facts about each ([`KindInfo`]). The board knows a kind by nothing else.

use crate::geom::{Mask, Turn};
use std::{fmt::Debug, hash::Hash};

/// A kind of tile, as an app defines it: one value per kind, all known when the app is built.
/// niri-dash's are its widgets (a clock, the wifi); a floor planner's are its machines.
pub trait Tile: Copy + Eq + Hash + Debug + 'static {
    /// What a kind belongs with: [`crate::autolayout`] keeps a group together, the groups in
    /// this order.
    type Group: Copy + Ord + Hash + Debug + 'static;

    /// A setting a kind has, in the order the settings card shows them.
    type Opt: Copy + Debug + 'static;

    /// An instance's settings, as the app keeps them.
    type Settings: Clone + Debug + Default + PartialEq;

    /// Every kind, in the app's order.
    const ALL: &'static [Self];

    /// Kinds that like to sit side by side ([`crate::autolayout`]'s "Neighbours"), every pair
    /// among them, to this degree. A line with two kinds is one pair; a negative number is a
    /// dislike. Later lines win over earlier ones.
    const AFFINITIES: &'static [(&'static [Self], f32)];

    fn info(self) -> &'static KindInfo<Self>;

    /// Its name in the config file and on the command line.
    fn name(self) -> &'static str;

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.name() == name)
    }

    /// Where it is in [`Tile::ALL`].
    fn index(self) -> usize {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }
}

/// Which cells a tile takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Footprint {
    /// A rectangle that can be resized between [`KindInfo::min_size`] and as big as you like
    /// (and made round, if [`KindInfo::can_be_round`]): a dashboard widget.
    Sized,

    /// A footprint of its own, one size, that turns by quarters: rows of `X` for a covered cell
    /// and `.` for an empty one (`&["X..", "XXX"]` is an L). A machine on a floor.
    Fixed(&'static [&'static str]),
}

/// The fixed facts about a kind of tile.
#[derive(Debug)]
pub struct KindInfo<K: Tile> {
    /// The name in the picker and the settings card.
    pub title: &'static str,

    /// The label `f` puts on it ([`crate::nav::assign_hints`]): two letters, its own, so none is
    /// the start of another.
    pub hint: &'static str,

    /// The line under the title in the picker.
    pub description: &'static str,

    /// (w, h) in cells of a new rectangular instance. This is also the size the tile looks best
    /// at, the one [`crate::autolayout`] aims for. For a [`Footprint::Fixed`] one, its size.
    pub default_size: (i32, i32),

    /// The smallest (w, h) a rectangular instance can be resized to.
    pub min_size: (i32, i32),

    /// The (w, h) past which a rectangular instance only gets emptier, not more useful. Nothing
    /// stops you from resizing beyond it; [`crate::autolayout`] avoids it.
    pub max_size: (i32, i32),

    pub group: K::Group,

    /// Whether a round version makes sense (lists don't fit in a circle).
    pub can_be_round: bool,

    /// Whether a new instance is round (at [`crate::ROUND_SIZE`]), and one in the config file
    /// without a `shape` too.
    pub starts_round: bool,

    /// Its settings, in the order the settings card shows them.
    pub settings: &'static [K::Opt],

    /// A themed icon name from the freedesktop icon naming spec (or one most themes have).
    pub icon: &'static str,

    pub footprint: Footprint,
}

impl<K: Tile> KindInfo<K> {
    /// Whether it has a footprint of its own, which turns and doesn't resize.
    pub fn is_fixed(&self) -> bool {
        matches!(self.footprint, Footprint::Fixed(_))
    }

    /// The cells it covers inside its rectangle, turned; `None` if it covers all of them.
    pub fn mask(&self, turn: Turn) -> Option<Mask> {
        match self.footprint {
            Footprint::Sized => None,
            Footprint::Fixed(rows) => {
                let m = Mask::from_rows(rows);
                (m.count() < m.w * m.h).then(|| m.turned(turn))
            }
        }
    }
}

/// What's wrong with an app's table of kinds: every kind's own hint, two letters and not the
/// start of another's; a fixed footprint as big as its sizes say; affinities between -1 and 1.
/// Each app runs this in a test.
pub fn check_kinds<K: Tile>() -> Vec<String> {
    let mut problems = Vec::new();
    for (i, a) in K::ALL.iter().enumerate() {
        let info = a.info();
        let hint = info.hint;
        if hint.chars().count() != 2 || !hint.chars().all(|c| c.is_ascii_lowercase()) {
            problems.push(format!("{a:?}: hint {hint:?} isn't two small letters"));
        }
        if hint.starts_with('f') {
            problems.push(format!(
                "{a:?}: hint {hint:?} starts with f, which shows the hints"
            ));
        }
        for b in &K::ALL[i + 1..] {
            if b.info().hint == hint {
                problems.push(format!("{a:?} and {b:?} have the same hint {hint:?}"));
            }
        }
        if K::from_name(a.name()) != Some(*a) {
            problems.push(format!("{a:?}: its name {:?} doesn't name it", a.name()));
        }
        if let Footprint::Fixed(rows) = info.footprint {
            let m = Mask::from_rows(rows);
            let size = (m.w, m.h);
            if m.count() == 0 {
                problems.push(format!("{a:?}: an empty footprint"));
            }
            if info.default_size != size || info.min_size != size || info.max_size != size {
                problems.push(format!(
                    "{a:?}: a fixed footprint of {size:?} needs that as its default, smallest and \
                     largest size"
                ));
            }
            if info.can_be_round || info.starts_round {
                problems.push(format!("{a:?}: a fixed footprint can't be round"));
            }
        }
        let (dw, dh) = info.default_size;
        let (mw, mh) = info.min_size;
        if mw > dw || mh > dh || mw < 1 || mh < 1 {
            problems.push(format!(
                "{a:?}: its smallest size is bigger than its default"
            ));
        }
    }
    for (set, v) in K::AFFINITIES {
        if !(-1.0..=1.0).contains(v) {
            problems.push(format!("affinity {v} of {set:?} is out of -1..=1"));
        }
    }
    problems
}
