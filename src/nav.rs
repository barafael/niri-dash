//! Keyboard navigation between widgets: the hint labels `f` shows on each tile, and which tile
//! Ctrl+h/j/k/l moves to.
//!
//! A label is the start of the widget's name, as short as the other widgets allow, so a widget
//! is reached by typing its name until it is the only one left: `v` for the volume, `ca` for the
//! calendar next to a clock (`clo`) and a clipboard (`cli`). Names of two words go by the first
//! one's initial: `cs` for claude-sessions, `sm` for system-monitor, `nl` for night-light.

use crate::layout::{Kind, Rect};

/// `f` shows the hints and, before anything is typed, hides them again (app.slint), so no
/// label may start with it.
#[cfg(test)]
const TRIGGER: char = 'f';

/// What a widget's label is the start of: its config name with the first word of a two-word
/// name cut down to its initial ("claude-sessions" → "csessions"), letters only.
fn name_key(kind: Kind) -> String {
    let words: Vec<&str> = kind.name().split('-').filter(|w| !w.is_empty()).collect();
    let mut key = String::new();
    for (i, w) in words.iter().enumerate() {
        if i + 1 < words.len() {
            key.extend(w.chars().next());
        } else {
            key.push_str(w);
        }
    }
    key.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The shortest start of `key` that no other of `keys` starts with, or None if `key` is itself
/// the start of another one.
fn unique_prefix(key: &str, keys: &[&str]) -> Option<String> {
    let others: Vec<&str> = keys.iter().copied().filter(|k| *k != key).collect();
    (1..=key.len())
        .map(|n| &key[..n])
        .find(|p| !others.iter().any(|o| o.starts_with(p)))
        .map(String::from)
}

/// Whether typing one label could stop at the other: one is the start of the other.
fn clash(a: &str, b: &str) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// A label for each of `widgets` (same order): its own, if it has one (`hint="…"` in
/// config.kdl, already checked there), or else the start of its name (see the module doc), so
/// moving a widget around doesn't change it. Widgets of the same kind add a number in id order
/// (`clo1`, `clo2`); no label is the start of another.
pub fn assign_hints(widgets: &[(u32, Kind, Option<&str>)]) -> Vec<String> {
    let mut labels = vec![String::new(); widgets.len()];
    // Their own first, in id order; one that clashes with an earlier one goes by its name.
    let mut by_id: Vec<usize> = (0..widgets.len()).collect();
    by_id.sort_by_key(|&i| widgets[i].0);
    for &i in &by_id {
        if let Some(h) = widgets[i].2
            && !h.is_empty()
            && !labels.iter().any(|l| !l.is_empty() && clash(l, h))
        {
            labels[i] = h.to_string();
        }
    }
    let own: Vec<String> = labels.iter().filter(|l| !l.is_empty()).cloned().collect();
    let rest: Vec<usize> = (0..widgets.len())
        .filter(|&i| labels[i].is_empty())
        .collect();
    let keys: Vec<String> = widgets.iter().map(|&(_, k, _)| name_key(k)).collect();
    let mut distinct: Vec<&str> = rest.iter().map(|&i| keys[i].as_str()).collect();
    distinct.sort_unstable();
    distinct.dedup();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for key in &distinct {
        let mut group: Vec<usize> = rest.iter().copied().filter(|&i| keys[i] == *key).collect();
        group.sort_by_key(|&i| widgets[i].0);
        let (stem, numbered) = match unique_prefix(key, &distinct) {
            Some(p) => (p, group.len() > 1),
            // Its whole name starts another one's: a digit sets it apart (the other label goes
            // on with a letter).
            None => (key.to_string(), true),
        };
        for (i, label) in numbered_labels(&stem, group.len(), numbered)
            .into_iter()
            .enumerate()
        {
            labels[group[i]] = label;
        }
        groups.push(group);
    }
    // A name that starts with a label of the file's own (`hint="c"` beside a clock) can't use
    // its start: it goes by a later part of its name.
    for group in groups {
        if !group
            .iter()
            .any(|&i| own.iter().any(|o| clash(o, &labels[i])))
        {
            continue;
        }
        let others: Vec<String> = (0..widgets.len())
            .filter(|i| !group.contains(i))
            .map(|i| labels[i].clone())
            .collect();
        let key = &keys[group[0]];
        let fits = |c: &Vec<String>| c.iter().all(|c| others.iter().all(|o| !clash(o, c)));
        let numbered = group.len() > 1;
        let found = (0..key.len())
            .map(|drop| &key[drop..])
            .filter(|k| !k.starts_with(['f', 'q']))
            .flat_map(|k| (1..=k.len()).map(move |n| &k[..n]))
            .map(|stem| numbered_labels(stem, group.len(), numbered))
            .find(fits)
            // Nothing in its name will do: two letters that are free.
            .or_else(|| {
                ('a'..='z')
                    .filter(|c| !matches!(c, 'f' | 'q'))
                    .flat_map(|a| ('a'..='z').map(move |b| format!("{a}{b}")))
                    .map(|stem| numbered_labels(&stem, group.len(), numbered))
                    .find(fits)
            });
        if let Some(found) = found {
            for (i, label) in found.into_iter().enumerate() {
                labels[group[i]] = label;
            }
        }
    }
    labels
}

/// `count` labels from `stem`: numbered (`clo1`, `clo2`, all of one width so `1` isn't the start
/// of `10`) or, for one alone, the stem itself.
fn numbered_labels(stem: &str, count: usize, numbered: bool) -> Vec<String> {
    let width = count.to_string().len();
    (1..=count)
        .map(|n| {
            if numbered {
                format!("{stem}{n:0width$}")
            } else {
                stem.to_string()
            }
        })
        .collect()
}

/// The widget whose label is `typed`: `Ok(Some(i))` for a full match, `Ok(None)` while `typed` is
/// still the start of some label, `Err(())` when it matches nothing.
pub fn pick(labels: &[String], typed: &str) -> Result<Option<usize>, ()> {
    let typed = typed.to_lowercase();
    if typed.is_empty() {
        return Ok(None);
    }
    if let Some(i) = labels.iter().position(|l| *l == typed) {
        return Ok(Some(i));
    }
    if labels.iter().any(|l| l.starts_with(&typed)) {
        Ok(None)
    } else {
        Err(())
    }
}

/// A direction to move in, as h/j/k/l.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Left,
    Down,
    Up,
    Right,
}

impl Dir {
    /// 0..3 for h, j, k, l (what the UI passes).
    pub fn from_index(i: i32) -> Option<Dir> {
        Some(match i {
            0 => Dir::Left,
            1 => Dir::Down,
            2 => Dir::Up,
            3 => Dir::Right,
            _ => return None,
        })
    }
}

/// The tile next to `tiles[from]` in `dir`: of the tiles whose centre lies that way, the ones
/// level with it come first (they share a row or column), then the nearest edge, then the one
/// best lined up with it.
pub fn neighbor(tiles: &[Rect], from: usize, dir: Dir) -> Option<usize> {
    let a = tiles.get(from)?;
    // Doubled, so centres stay whole numbers.
    let centre = |r: &Rect| (2 * r.col + r.w, 2 * r.row + r.h);
    let (ax, ay) = centre(a);
    tiles
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != from)
        .filter_map(|(i, b)| {
            let (bx, by) = centre(b);
            let overlaps_rows = b.row < a.row + a.h && a.row < b.row + b.h;
            let overlaps_cols = b.col < a.col + a.w && a.col < b.col + b.w;
            let (ahead, gap, level, off) = match dir {
                Dir::Left => (
                    bx < ax,
                    a.col - (b.col + b.w),
                    overlaps_rows,
                    (by - ay).abs(),
                ),
                Dir::Right => (
                    bx > ax,
                    b.col - (a.col + a.w),
                    overlaps_rows,
                    (by - ay).abs(),
                ),
                Dir::Up => (
                    by < ay,
                    a.row - (b.row + b.h),
                    overlaps_cols,
                    (bx - ax).abs(),
                ),
                Dir::Down => (
                    by > ay,
                    b.row - (a.row + a.h),
                    overlaps_cols,
                    (bx - ax).abs(),
                ),
            };
            ahead.then_some((i, (!level, gap.max(0), off)))
        })
        .min_by_key(|&(_, key)| key)
        .map(|(i, _)| i)
}

/// Where the keys go in from the bare dashboard: the widget entered `last`, if it is still
/// there, or else the top-left one.
pub fn start(tiles: &[(u32, Rect)], last: u32) -> Option<u32> {
    if tiles.iter().any(|&(id, _)| id == last) {
        return Some(last);
    }
    tiles
        .iter()
        .min_by_key(|(_, r)| (r.row, r.col))
        .map(|&(id, _)| id)
}

impl Dir {
    /// One cell that way, as (columns, rows).
    pub fn step(self) -> (i32, i32) {
        match self {
            Dir::Left => (-1, 0),
            Dir::Down => (0, 1),
            Dir::Up => (0, -1),
            Dir::Right => (1, 0),
        }
    }

    /// The other way.
    pub fn opposite(self) -> Dir {
        match self {
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
        }
    }
}

/// What a key of the resize mode does: it pulls the `edge` side out (`grow`) or in. A widget that
/// can't grow that way (something is in the way, or the grid ends) tries the opposite side.
pub fn size_edges(edge: Dir, grow: bool) -> (Dir, Option<Dir>) {
    (edge, grow.then_some(edge.opposite()))
}

/// `r` with its `edge` side pushed out one cell (`grow`) or pulled in, for the keyboard's resize
/// mode (see [`size_edges`]). Round widgets stay square, so either side changes both. None if it would go below `min`.
pub fn resized(r: Rect, edge: Dir, grow: bool, round: bool, min: (i32, i32)) -> Option<Rect> {
    let d = if grow { 1 } else { -1 };
    let sideways = matches!(edge, Dir::Left | Dir::Right);
    let (mut w, mut h) = if sideways {
        (r.w + d, r.h)
    } else {
        (r.w, r.h + d)
    };
    if round {
        let s = if sideways { w } else { h };
        (w, h) = (s, s);
    }
    if w < min.0 || h < min.1 {
        return None;
    }
    Some(Rect {
        col: if edge == Dir::Left {
            r.col + r.w - w
        } else {
            r.col
        },
        row: if edge == Dir::Up {
            r.row + r.h - h
        } else {
            r.row
        },
        w,
        h,
    })
}

/// A quick tip: the keys on the cap, and what they do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    pub key: String,
    pub does: String,
}

/// One of a widget's own keys (`KeyBind` in ui/data.slint).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bind {
    pub key: String,
    pub key2: String,
    pub does: String,
    pub on: bool,
    /// The first press only arms it; the second does it (see `KeyBind` in ui/data.slint).
    pub confirm: bool,
}

/// The keys the dashboard keeps for itself while a widget is entered (ui/app.slint): a widget
/// that listed one would show a key that never reaches it. (`q` is Escape's other key.)
pub const DASHBOARD_KEYS: [&str; 8] = ["e", "s", "f", "q", "H", "J", "K", "L"];

/// Whether a bind's key is the one pressed (`text` is the key event's text). "Space" is the
/// space bar and "0-9" any digit.
fn key_is(key: &str, text: &str) -> bool {
    match key {
        "" => false,
        "Space" => text == " ",
        "0-9" => text.len() == 1 && text.as_bytes()[0].is_ascii_digit(),
        _ => key == text,
    }
}

/// Which of `binds` the key pressed is, if that one is on.
pub fn find_bind(binds: &[Bind], text: &str) -> Option<usize> {
    binds
        .iter()
        .position(|b| b.on && (key_is(&b.key, text) || key_is(&b.key2, text)))
}

/// What the quick tips show for a widget: the general keys before, its own that are on, the
/// general keys after; the ones that do nothing just now (no `does`) are left out. The `armed`
/// bind waits for its key again, and says so.
pub fn shown(head: &[Tip], binds: &[Bind], armed: Option<usize>, tail: &[Tip]) -> Vec<Tip> {
    let general = |t: &&Tip| !t.does.is_empty();
    let own = binds
        .iter()
        .enumerate()
        .filter(|(_, b)| b.on && !b.does.is_empty())
        .map(|(i, b)| Tip {
            key: if b.key2.is_empty() {
                b.key.clone()
            } else {
                format!("{} {}", b.key, b.key2)
            },
            does: if armed == Some(i) {
                format!("again: {}", b.does)
            } else {
                b.does.clone()
            },
        });
    let all = head
        .iter()
        .filter(general)
        .cloned()
        .chain(own)
        .chain(tail.iter().filter(general).cloned());
    // Keys next to each other that do the same share a tip ("j k h l quieter, louder").
    let mut out: Vec<Tip> = Vec::new();
    for t in all {
        match out.last_mut() {
            Some(last) if last.does == t.does => {
                last.key = format!("{} {}", last.key, t.key);
            }
            _ => out.push(t),
        }
    }
    out
}

/// The room between two tips (the strip's spacing in ui/common.slint).
const TIP_GAP: f32 = 16.0;

/// How wide a tip is drawn, at most: text isn't measured here, so every letter counts as a
/// fairly wide one (the cap is 12 px semibold with 12 px of padding, the words are 14 px, 6 px
/// between; as drawn, a letter of either comes to 6 to 7 px).
fn tip_width(t: &Tip) -> f32 {
    let cap = if t.key.is_empty() {
        0.0
    } else {
        t.key.chars().count() as f32 * 7.2 + 12.0 + 6.0
    };
    cap + t.does.chars().count() as f32 * 7.6
}

/// Tips broken into lines no wider than `width`, in order. A tip wider than a whole line gets
/// one to itself.
pub fn pack(tips: &[Tip], width: f32) -> Vec<Vec<Tip>> {
    let mut rows: Vec<Vec<Tip>> = Vec::new();
    let mut used = 0.0;
    for t in tips {
        let w = tip_width(t);
        match rows.last_mut() {
            Some(row) if used + TIP_GAP + w <= width => {
                row.push(t.clone());
                used += TIP_GAP + w;
            }
            _ => {
                rows.push(vec![t.clone()]);
                used = w;
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use strum::IntoEnumIterator;

    fn tip(key: &str, does: &str) -> Tip {
        Tip {
            key: key.into(),
            does: does.into(),
        }
    }

    fn bind(key: &str, key2: &str, does: &str, on: bool) -> Bind {
        Bind {
            key: key.into(),
            key2: key2.into(),
            does: does.into(),
            on,
            confirm: false,
        }
    }

    #[test]
    fn only_binds_that_are_on_are_found_and_shown() {
        let binds = [
            bind("d", "x", "close", true),
            bind("u", "", "unmount", false),
            bind("Space", "", "pause", true),
            bind("0-9", "", "level", true),
        ];
        assert_eq!(find_bind(&binds, "d"), Some(0));
        assert_eq!(find_bind(&binds, "x"), Some(0));
        assert_eq!(find_bind(&binds, "u"), None);
        assert_eq!(find_bind(&binds, " "), Some(2));
        assert_eq!(find_bind(&binds, "7"), Some(3));
        assert_eq!(find_bind(&binds, "q"), None);
        assert_eq!(find_bind(&binds, ""), None);
        let l = shown(
            &[tip("j k", "move"), tip("Enter", "")],
            &binds,
            None,
            &[tip("Esc", "back")],
        );
        let keys: Vec<&str> = l.iter().map(|t| t.key.as_str()).collect();
        assert_eq!(keys, ["j k", "d x", "Space", "0-9", "Esc"]);
        let l = shown(
            &[tip("j k", "louder"), tip("h l", "louder")],
            &[],
            None,
            &[],
        );
        assert_eq!(l, [tip("j k h l", "louder")]);
    }

    #[test]
    fn an_armed_bind_asks_for_its_key_again() {
        let binds = [
            bind("d", "x", "dismiss", true),
            bind("D", "X", "clear all", true),
        ];
        let l = shown(&[], &binds, Some(1), &[]);
        assert_eq!(l, [tip("d x", "dismiss"), tip("D X", "again: clear all")]);
        assert_eq!(shown(&[], &binds, None, &[])[1], tip("D X", "clear all"));
    }

    #[test]
    fn tips_wrap_in_order() {
        let tips: Vec<Tip> = (0..6).map(|i| tip("k", &format!("thing {i}"))).collect();
        let one = pack(&tips, 10_000.0);
        assert_eq!(one.len(), 1);
        let rows = pack(&tips, 200.0);
        assert!(rows.len() > 1);
        let flat: Vec<Tip> = rows.iter().flatten().cloned().collect();
        assert_eq!(flat, tips);
        // Too narrow for any: one each, none lost.
        assert_eq!(pack(&tips, 1.0).len(), 6);
        assert!(pack(&[], 100.0).is_empty());
    }

    #[test]
    fn resize_keys_pull_their_own_side_and_fall_back_to_the_other() {
        assert_eq!(size_edges(Dir::Right, true), (Dir::Right, Some(Dir::Left)));
        assert_eq!(size_edges(Dir::Left, true), (Dir::Left, Some(Dir::Right)));
        assert_eq!(size_edges(Dir::Down, true), (Dir::Down, Some(Dir::Up)));
        assert_eq!(size_edges(Dir::Up, true), (Dir::Up, Some(Dir::Down)));
        // Shift pulls the same side in, and has no fallback.
        assert_eq!(size_edges(Dir::Right, false), (Dir::Right, None));
        assert_eq!(size_edges(Dir::Left, false), (Dir::Left, None));
        assert_eq!(size_edges(Dir::Down, false), (Dir::Down, None));
        assert_eq!(size_edges(Dir::Up, false), (Dir::Up, None));
    }

    fn rect(col: i32, row: i32, w: i32, h: i32) -> Rect {
        Rect { col, row, w, h }
    }

    /// Widgets without labels of their own.
    fn auto(w: &[(u32, Kind)]) -> Vec<(u32, Kind, Option<&'static str>)> {
        w.iter().map(|&(id, k)| (id, k, None)).collect()
    }

    /// Labels are fine: none empty, none twice, none the start of another, none starting with f
    /// or q.
    fn assert_sound(l: &[String]) {
        for (i, a) in l.iter().enumerate() {
            assert!(
                !a.is_empty() && !a.starts_with(TRIGGER) && !a.starts_with('q'),
                "{a:?}"
            );
            for (j, b) in l.iter().enumerate() {
                assert!(i == j || !b.starts_with(a.as_str()), "{a:?} starts {b:?}");
            }
        }
    }

    #[test]
    fn a_label_of_its_own() {
        use Kind::*;
        let l = assign_hints(&[(1, Wifi, Some("w")), (2, Weather, None), (3, Clock, None)]);
        assert_eq!(l, ["w", "e", "c"], "the weather can't start with w now");
        assert_sound(&l);
        // c is taken: the clock and the calendar go by later parts of their names.
        let l = assign_hints(&[(1, Clock, None), (2, Calendar, None), (3, Wifi, Some("c"))]);
        assert_eq!(l[2], "c");
        assert_sound(&l);
        // Two clocks, and c taken: numbered as before, from another stem.
        let l = assign_hints(&[(1, Clock, None), (2, Clock, None), (3, Wifi, Some("c"))]);
        assert_sound(&l);
        assert!(l[0].ends_with('1') && l[1].ends_with('2'), "{l:?}");
        // Of two that clash, the one with the lower id keeps its own.
        let l = assign_hints(&[(2, Clock, Some("ab")), (1, Wifi, Some("a"))]);
        assert_eq!(l[1], "a");
        assert_eq!(l[0], "c");
        assert_sound(&l);
    }

    #[test]
    fn labels_are_name_starts() {
        let l = assign_hints(&auto(&[
            (1, Kind::Wifi),
            (2, Kind::Clock),
            (3, Kind::Bluetooth),
        ]));
        assert_eq!(l, ["w", "c", "b"]);
    }

    #[test]
    fn the_default_dashboard() {
        use Kind::*;
        let kinds = [
            Clock,
            Weather,
            Calendar,
            Session,
            Windows,
            ClaudeSessions,
            Media,
            Tray,
            Notifications,
            Clipboard,
            Volume,
            Brightness,
            Wifi,
            Bluetooth,
            Battery,
            SystemMonitor,
        ];
        let all: Vec<(u32, Kind)> = kinds
            .iter()
            .enumerate()
            .map(|(i, &k)| (i as u32, k))
            .collect();
        let l = assign_hints(&auto(&all));
        assert_eq!(
            l,
            [
                "clo", "we", "ca", "se", "win", "cs", "m", "t", "n", "cli", "v", "br", "wif", "bl",
                "ba", "sm"
            ]
        );
    }

    #[test]
    fn two_word_names_go_by_initial() {
        assert_eq!(name_key(Kind::ClaudeSessions), "csessions");
        assert_eq!(name_key(Kind::NightLight), "nlight");
        assert_eq!(name_key(Kind::Wifi), "wifi");
        let l = assign_hints(&auto(&[(1, Kind::ClaudeSessions), (2, Kind::ClaudeUsage)]));
        assert_eq!(l, ["cs", "cu"]);
    }

    #[test]
    fn same_kind_gets_numbers_by_id() {
        let l = assign_hints(&auto(&[
            (7, Kind::Clock),
            (3, Kind::Clock),
            (9, Kind::Calendar),
        ]));
        assert_eq!(l, ["cl2", "cl1", "ca"]);
        let l = assign_hints(&auto(&[
            (7, Kind::Clock),
            (3, Kind::Clock),
            (5, Kind::Timer),
        ]));
        assert_eq!(l, ["c2", "c1", "t"]);
    }

    #[test]
    fn numbers_keep_one_width() {
        let all: Vec<(u32, Kind)> = (0..12).map(|i| (i, Kind::Notes)).collect();
        let l = assign_hints(&auto(&all));
        assert_eq!(l[0], "n01");
        assert_eq!(l[11], "n12");
        assert_sound(&l);
    }

    #[test]
    fn a_name_inside_another() {
        // Made-up names: one is the whole start of the other.
        let keys = ["note", "notes"];
        assert_eq!(unique_prefix("note", &keys), None);
        assert_eq!(unique_prefix("notes", &keys).as_deref(), Some("notes"));
    }

    #[test]
    fn labels_dont_depend_on_order() {
        let a = assign_hints(&auto(&[
            (1, Kind::Clock),
            (2, Kind::Calendar),
            (3, Kind::Clock),
        ]));
        let b = assign_hints(&auto(&[
            (3, Kind::Clock),
            (1, Kind::Clock),
            (2, Kind::Calendar),
        ]));
        assert_eq!(
            (a[0].as_str(), a[1].as_str(), a[2].as_str()),
            (b[1].as_str(), b[2].as_str(), b[0].as_str())
        );
    }

    #[test]
    fn every_kind_at_once() {
        let all: Vec<(u32, Kind)> = Kind::iter()
            .enumerate()
            .map(|(i, k)| (i as u32, k))
            .collect();
        let l = assign_hints(&auto(&all));
        assert_sound(&l);
        // Short enough to type: a few letters at most.
        assert!(l.iter().all(|s| s.len() <= 4), "{l:?}");
    }

    #[test]
    fn many_of_every_kind() {
        let all: Vec<(u32, Kind)> = (0..80)
            .map(|i| (i, Kind::iter().nth(i as usize % 31).unwrap()))
            .collect();
        assert_sound(&assign_hints(&auto(&all)));
    }

    #[test]
    fn picking() {
        let l: Vec<String> = ["ca", "cb", "da"].map(String::from).into();
        assert_eq!(pick(&l, "c"), Ok(None));
        assert_eq!(pick(&l, "CB"), Ok(Some(1)));
        assert_eq!(pick(&l, "x"), Err(()));
        assert_eq!(pick(&l, "cx"), Err(()));
    }

    #[test]
    fn sizing_moves_the_named_edge() {
        let r = rect(4, 2, 3, 2);
        let grow = |e| resized(r, e, true, false, (2, 1)).unwrap();
        assert_eq!(grow(Dir::Right), rect(4, 2, 4, 2));
        assert_eq!(grow(Dir::Left), rect(3, 2, 4, 2));
        assert_eq!(grow(Dir::Down), rect(4, 2, 3, 3));
        assert_eq!(grow(Dir::Up), rect(4, 1, 3, 3));
        let shrink = |e| resized(r, e, false, false, (2, 1));
        assert_eq!(shrink(Dir::Right), Some(rect(4, 2, 2, 2)));
        assert_eq!(shrink(Dir::Left), Some(rect(5, 2, 2, 2)));
        assert_eq!(shrink(Dir::Up), Some(rect(4, 3, 3, 1)));
        // Not below the minimum.
        assert_eq!(
            resized(rect(0, 0, 2, 1), Dir::Down, false, false, (2, 1)),
            None
        );
    }

    #[test]
    fn round_widgets_stay_square() {
        let r = rect(4, 2, 2, 2);
        assert_eq!(
            resized(r, Dir::Right, true, true, (1, 1)),
            Some(rect(4, 2, 3, 3))
        );
        assert_eq!(
            resized(r, Dir::Up, true, true, (1, 1)),
            Some(rect(4, 1, 3, 3))
        );
        assert_eq!(
            resized(r, Dir::Left, false, true, (1, 1)),
            Some(rect(5, 2, 1, 1))
        );
    }

    #[test]
    fn neighbors() {
        // A B
        // C D D   (D is wide)
        // E
        let t = [
            rect(0, 0, 2, 2), // A
            rect(2, 0, 2, 2), // B
            rect(0, 2, 2, 2), // C
            rect(2, 2, 4, 2), // D
            rect(0, 4, 2, 1), // E
        ];
        assert_eq!(neighbor(&t, 0, Dir::Right), Some(1));
        assert_eq!(neighbor(&t, 0, Dir::Down), Some(2));
        assert_eq!(neighbor(&t, 0, Dir::Left), None);
        assert_eq!(neighbor(&t, 0, Dir::Up), None);
        assert_eq!(neighbor(&t, 1, Dir::Down), Some(3));
        assert_eq!(neighbor(&t, 3, Dir::Left), Some(2));
        assert_eq!(neighbor(&t, 3, Dir::Up), Some(1));
        assert_eq!(neighbor(&t, 2, Dir::Down), Some(4));
        // Nothing level with E to the right: the nearest tile that way.
        assert_eq!(neighbor(&t, 4, Dir::Right), Some(3));
    }

    #[test]
    fn the_start_is_the_last_one_or_the_top_left() {
        let t = [
            (4, rect(3, 0, 2, 2)),
            (7, rect(0, 1, 2, 2)),
            (9, rect(1, 0, 1, 1)),
        ];
        assert_eq!(start(&t, 7), Some(7));
        assert_eq!(start(&t, 0), Some(9), "row 0 first, then the column");
        assert_eq!(start(&t, 5), Some(9), "a widget that went");
        assert_eq!(start(&[], 7), None);
    }

    #[test]
    fn level_tiles_beat_nearer_diagonal_ones() {
        // A sits left; B is far right on the same rows; C is just right but lower.
        let t = [rect(0, 0, 1, 1), rect(5, 0, 1, 1), rect(1, 1, 1, 1)];
        assert_eq!(neighbor(&t, 0, Dir::Right), Some(1));
    }
}
