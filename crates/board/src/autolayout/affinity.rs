//! Which tiles like to sit next to each other.
//!
//! [`affinity`] says, for two kinds of tile, how much they belong together: 1.0 is "right beside
//! each other" (in niri-dash the volume and the brightness), 0.0 doesn't care, -1.0 "keep apart".
//! The "Neighbours" auto-layout ([`crate::autolayout::Algo::Neighbours`]) pulls liked pairs
//! together and pushes disliked ones apart.
//!
//! It comes in layers, so the app's table stays short: tiles of one [`Tile::Group`] get a small
//! baseline liking, then each line of [`Tile::AFFINITIES`] sets the pairs it lists, later lines
//! over earlier ones.

use crate::Tile;

/// How much two tiles of the same group like each other when nothing says otherwise.
pub const SAME_GROUP: f32 = 0.25;

/// Two tiles of one kind (two clocks, say).
pub const SAME_KIND: f32 = 0.5;

/// How much `a` and `b` like to be neighbours, from -1.0 to 1.0. Symmetric.
pub fn affinity<K: Tile>(a: K, b: K) -> f32 {
    let base = if a == b {
        SAME_KIND
    } else if a.info().group == b.info().group {
        SAME_GROUP
    } else {
        0.0
    };
    K::AFFINITIES
        .iter()
        .rev()
        .find(|(set, _)| a != b && set.contains(&a) && set.contains(&b))
        .map_or(base, |&(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Kind::{self, *};

    #[test]
    fn symmetric_and_in_range() {
        for &a in Kind::ALL {
            for &b in Kind::ALL {
                let v = affinity(a, b);
                assert_eq!(v, affinity(b, a), "{a:?} {b:?}");
                assert!((-1.0..=1.0).contains(&v), "{a:?} {b:?} {v}");
            }
        }
    }

    #[test]
    fn layers() {
        assert_eq!(affinity(Wifi, Bluetooth), 1.0, "a line of the table");
        assert_eq!(affinity(Clock, Weather), -0.5, "a later line wins");
        assert_eq!(affinity(Clock, Notes), 0.0, "no group, no line");
        assert_eq!(affinity(Ell, Bar), SAME_GROUP);
        assert_eq!(affinity(Clock, Clock), SAME_KIND);
    }
}
