//! Which widgets like to sit next to each other.
//!
//! [`affinity`] says, for two kinds of widget, how much they belong together: 1.0 is "right
//! beside each other" (volume and brightness), 0.0 doesn't care (notifications and the
//! weather), -1.0 "keep apart" (the session buttons and the window list). The "Neighbours"
//! auto-layout ([`crate::autolayout::Algo::Neighbours`]) pulls liked pairs together and pushes
//! disliked ones apart.
//!
//! The matrix is built in layers, so the app's table stays short: widgets of one
//! [`Group`](crate::tiles::Group) get a small baseline liking, then each line of
//! [`AFFINITIES`](crate::tiles::AFFINITIES) sets the pairs it lists, later lines over earlier
//! ones. Tune it by editing that table, in src/tiles.

use crate::tiles::Kind;
use std::sync::OnceLock;
use strum::IntoEnumIterator;

/// How much two widgets of the same group like each other when nothing says otherwise.
const SAME_GROUP: f32 = 0.25;
/// Two widgets of one kind (two clocks, say).
const SAME_KIND: f32 = 0.5;

type Matrix = [[f32; KINDS]; KINDS];

/// How many kinds there are.
const KINDS: usize = <Kind as strum::EnumCount>::COUNT;

fn index(k: Kind) -> usize {
    Kind::iter().position(|o| o == k).unwrap_or(0)
}

fn matrix() -> &'static Matrix {
    static M: OnceLock<Box<Matrix>> = OnceLock::new();
    M.get_or_init(|| {
        let kinds: Vec<Kind> = Kind::iter().collect();
        let mut m = Box::new([[0.0; KINDS]; KINDS]);
        for (i, a) in kinds.iter().enumerate() {
            for (j, b) in kinds.iter().enumerate() {
                m[i][j] = if i == j {
                    SAME_KIND
                } else if a.info().group == b.info().group {
                    SAME_GROUP
                } else {
                    0.0
                };
            }
        }
        for (set, v) in crate::tiles::AFFINITIES {
            for a in set.iter() {
                for b in set.iter().filter(|b| *b != a) {
                    m[index(*a)][index(*b)] = *v;
                    m[index(*b)][index(*a)] = *v;
                }
            }
        }
        m
    })
}

/// How much `a` and `b` like to be neighbours, from -1.0 to 1.0. Symmetric.
pub fn affinity(a: Kind, b: Kind) -> f32 {
    matrix()[index(a)][index(b)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    #[test]
    fn symmetric_and_in_range() {
        for a in Kind::iter() {
            for b in Kind::iter() {
                let v = affinity(a, b);
                assert_eq!(v, affinity(b, a), "{a:?} {b:?}");
                assert!((-1.0..=1.0).contains(&v), "{a:?} {b:?} {v}");
            }
        }
    }

    #[test]
    fn the_examples() {
        assert_eq!(affinity(Volume, Brightness), 1.0);
        assert_eq!(affinity(Wifi, Bluetooth), 1.0);
        assert_eq!(affinity(Clock, Calendar), 1.0);
        assert!(affinity(Memory, Gpu) >= 0.7);
        assert!(affinity(Session, Windows) < 0.0);
        assert_eq!(affinity(Notifications, Weather), 0.0);
        assert_eq!(affinity(Clock, Clock), SAME_KIND);
    }

    /// A kind added without a thought for its neighbours fails here.
    #[test]
    fn every_kind_has_a_partner() {
        for a in Kind::iter() {
            let best = Kind::iter()
                .filter(|b| *b != a)
                .map(|b| affinity(a, b))
                .fold(f32::MIN, f32::max);
            assert!(best >= 0.2, "{a:?} likes nobody ({best})");
        }
    }

    #[test]
    fn the_matrix_covers_every_kind() {
        assert_eq!(Kind::iter().count(), KINDS);
    }
}
