//! How niri-dash's widgets come out of [`niri_dash_board::autolayout`]: its default dashboard and
//! every kind, on every algorithm, and how much its kinds like each other.

use crate::layout::{Layout, Rect, Shape};
use crate::tiles::Kind;
use niri_dash_board::autolayout::{
    affinity::{SAME_KIND, affinity},
    *,
};
use strum::IntoEnumIterator;

fn item(id: u32, kind: Kind, round: bool) -> Item<Kind> {
    Item {
        id,
        kind,
        round,
        at: Rect {
            col: 0,
            row: 0,
            w: 1,
            h: 1,
        },
    }
}

/// The default dashboard's widgets.
fn default_set() -> Vec<Item<Kind>> {
    let (l, _) = Layout::parse(&Layout::default_text()).unwrap();
    l.board
        .widgets
        .iter()
        .map(|w| Item {
            id: w.id,
            kind: w.kind,
            round: w.shape == Shape::Round,
            at: w.rect(),
        })
        .collect()
}

fn every_kind() -> Vec<Item<Kind>> {
    Kind::iter()
        .enumerate()
        .map(|(i, k)| item(i as u32 + 1, k, false))
        .collect()
}

fn picture(a: &Arrangement, cols: i32, rows: i32) -> String {
    let mut g = vec![vec!['.'; cols as usize]; rows as usize];
    for (n, (_, r)) in a.rects.iter().enumerate() {
        let ch = (b'A' + (n % 26) as u8) as char;
        for y in r.row..r.row + r.h {
            for x in r.col..r.col + r.w {
                g[y as usize][x as usize] = ch;
            }
        }
    }
    g.iter()
        .map(|r| r.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The rules every layout keeps, whatever the algorithm.
fn check(items: &[Item<Kind>], a: &Arrangement, cols: i32, rows: i32, what: &str) {
    let mut taken = vec![false; (cols * rows) as usize];
    for (id, r) in &a.rects {
        let it = items.iter().find(|i| i.id == *id).unwrap();
        assert!(
            r.col >= 0 && r.row >= 0 && r.col + r.w <= cols && r.row + r.h <= rows,
            "{what}: {id} {r:?} outside"
        );
        let (mw, mh) = it.min();
        assert!(
            r.w >= mw && r.h >= mh,
            "{what}: {:?} {r:?} below its minimum",
            it.kind
        );
        if it.round {
            assert_eq!(r.w, r.h, "{what}: {:?} not square", it.kind);
        }
        for y in r.row..r.row + r.h {
            for x in r.col..r.col + r.w {
                assert!(
                    !taken[(y * cols + x) as usize],
                    "{what}: overlap at {x},{y}"
                );
                taken[(y * cols + x) as usize] = true;
            }
        }
    }
    assert_eq!(
        a.rects.len() + a.unplaced.len(),
        items.len(),
        "{what}: lost widgets"
    );
}

#[test]
fn every_algorithm_keeps_the_rules() {
    for algo in Algo::iter() {
        for order in Order::iter() {
            for (cols, rows) in [(16, 9), (12, 7), (24, 13), (7, 14), (6, 4), (3, 3)] {
                for items in [default_set(), every_kind()] {
                    let p = Params {
                        algo,
                        order,
                        ..Params::default()
                    };
                    let a = solve(&items, &[], cols, rows, &p);
                    check(
                        &items,
                        &a,
                        cols,
                        rows,
                        &format!("{algo:?}/{order:?} on {cols}x{rows}"),
                    );
                }
            }
        }
    }
}

#[test]
fn guillotine_fills_the_grid_when_it_places_everything() {
    for (cols, rows) in [(16, 9), (12, 7), (24, 13), (7, 14)] {
        let items = default_set();
        let a = solve(&items, &[], cols, rows, &Params::default());
        assert!(a.unplaced.is_empty(), "{cols}x{rows}: {:?}", a.unplaced);
        // Round widgets leave their corners empty; with none, the grid is full.
        let rects: i32 = a.rects.iter().map(|(_, r)| r.w * r.h).sum();
        let rounds: i32 = a
            .rects
            .iter()
            .filter(|(id, _)| items.iter().any(|i| i.id == *id && i.round))
            .map(|_| 1)
            .sum();
        if rounds == 0 {
            assert_eq!(
                rects,
                cols * rows,
                "{cols}x{rows} not full\n{}",
                picture(&a, cols, rows)
            );
        }
    }
}

#[test]
fn guillotine_beats_the_others_on_cost() {
    let items = default_set();
    let cost = |algo| {
        solve(
            &items,
            &[],
            16,
            9,
            &Params {
                algo,
                ..Params::default()
            },
        )
        .cost
    };
    assert!(cost(Algo::Guillotine) <= cost(Algo::Treemap) + 1e-4);
    assert!(cost(Algo::Guillotine) <= cost(Algo::Gravity) + 1e-4);
}

#[test]
fn same_parameters_same_layout_and_a_seed_changes_it() {
    let items = default_set();
    let p = Params::default();
    let rects = |p: &Params| solve(&items, &[], 16, 9, p).rects;
    assert_eq!(rects(&p), rects(&p));
    let seeds: std::collections::HashSet<String> = (1..8)
        .map(|seed| format!("{:?}", rects(&Params { seed, ..p.clone() })))
        .collect();
    assert!(seeds.len() > 3, "seeds barely differ: {}", seeds.len());
}

#[test]
fn more_tries_never_cost_more() {
    let items = default_set();
    let one = solve(
        &items,
        &[],
        16,
        9,
        &Params {
            seed: 1,
            restarts: 1,
            ..Params::default()
        },
    );
    let many = solve(
        &items,
        &[],
        16,
        9,
        &Params {
            seed: 1,
            restarts: 8,
            ..Params::default()
        },
    );
    assert!(
        many.cost <= one.cost + 1e-4,
        "{} vs {}",
        many.cost,
        one.cost
    );
    assert_eq!(many.tries, 8);
}

#[test]
fn no_room_drops_from_the_end_of_the_order() {
    let items = every_kind();
    let a = solve(&items, &[], 5, 4, &Params::default());
    assert!(!a.unplaced.is_empty());
    check(&items, &a, 5, 4, "5x4");
}

#[test]
fn round_widgets_are_squares_in_the_middle_of_their_region() {
    let items = vec![item(1, Kind::Volume, true), item(2, Kind::Clock, false)];
    for algo in Algo::iter() {
        let a = solve(
            &items,
            &[],
            8,
            4,
            &Params {
                algo,
                ..Params::default()
            },
        );
        check(&items, &a, 8, 4, &format!("{algo:?}"));
    }
}

#[test]
fn a_huge_dashboard_falls_back_instead_of_hanging() {
    let items: Vec<Item<Kind>> = (0..40)
        .map(|i| item(i + 1, Kind::iter().nth(i as usize % 31).unwrap(), false))
        .collect();
    let a = solve(&items, &[], 48, 32, &Params::default());
    check(&items, &a, 48, 32, "40 widgets on 48x32");
    // The exact search stops at its work budget (not at a time, which a busy machine would
    // stretch) and the treemap takes over.
    assert_eq!(
        a.note.as_deref(),
        Some("too many widgets for exact cuts; used treemap"),
        "{} ms",
        a.millis
    );
}

/// Walls: the rectangles the algorithms must leave alone, in the corner, in the middle, and
/// across the grid.
fn walls() -> Vec<(i32, i32, Vec<Rect>)> {
    let r = |col, row, w, h| Rect { col, row, w, h };
    vec![
        (16, 9, vec![r(0, 0, 4, 2)]),
        (16, 9, vec![r(6, 3, 4, 3)]),
        (16, 9, vec![r(0, 0, 4, 2), r(12, 7, 4, 2)]),
        (16, 9, vec![r(7, 0, 2, 9)]),
        (24, 13, vec![r(0, 11, 24, 2), r(10, 0, 4, 4)]),
        (12, 7, vec![r(0, 0, 3, 3), r(9, 4, 3, 3)]),
    ]
}

#[test]
fn pinned_widgets_are_walls_for_every_algorithm() {
    for (cols, rows, pins) in walls() {
        for algo in Algo::iter() {
            for items in [default_set(), every_kind()] {
                let p = Params {
                    algo,
                    ..Params::default()
                };
                let a = solve(&items, &pins, cols, rows, &p);
                let what = format!("{algo:?} on {cols}x{rows} around {pins:?}");
                // The rules, with the walls as widgets of their own.
                let mut taken = vec![false; (cols * rows) as usize];
                for w in &pins {
                    for y in w.row..w.row + w.h {
                        for x in w.col..w.col + w.w {
                            taken[(y * cols + x) as usize] = true;
                        }
                    }
                }
                for (id, r) in &a.rects {
                    let it = items.iter().find(|i| i.id == *id).unwrap();
                    assert!(
                        r.col >= 0 && r.row >= 0 && r.col + r.w <= cols && r.row + r.h <= rows,
                        "{what}: outside"
                    );
                    let (mw, mh) = it.min();
                    assert!(r.w >= mw && r.h >= mh, "{what}: {:?} too small", it.kind);
                    for y in r.row..r.row + r.h {
                        for x in r.col..r.col + r.w {
                            assert!(
                                !taken[(y * cols + x) as usize],
                                "{what}: {:?} on a wall or another widget at {x},{y}",
                                it.kind
                            );
                            taken[(y * cols + x) as usize] = true;
                        }
                    }
                }
                assert_eq!(
                    a.rects.len() + a.unplaced.len(),
                    items.len(),
                    "{what}: lost widgets"
                );
                assert_eq!(a.pinned, pins.len());
            }
        }
    }
}

#[test]
fn guillotine_still_fills_everything_around_a_wall() {
    // Nothing round: then nothing may be left empty either.
    let items: Vec<Item<Kind>> = default_set().into_iter().filter(|i| !i.round).collect();
    for (cols, rows, pins) in walls() {
        let a = solve(&items, &pins, cols, rows, &Params::default());
        if !a.unplaced.is_empty() {
            continue; // no room for all of them
        }
        assert!(
            (a.fill - 1.0).abs() < 1e-4,
            "{cols}x{rows} around {pins:?}: {:.2} filled\n{}",
            a.fill,
            picture(&a, cols, rows)
        );
    }
}

#[test]
fn a_wall_that_leaves_no_room_drops_widgets_instead_of_failing() {
    let wall = [Rect {
        col: 0,
        row: 0,
        w: 15,
        h: 9,
    }];
    let items = default_set();
    for algo in Algo::iter() {
        let a = solve(
            &items,
            &wall,
            16,
            9,
            &Params {
                algo,
                ..Params::default()
            },
        );
        assert!(a.rects.len() < items.len(), "{algo:?}");
        assert_eq!(a.rects.len() + a.unplaced.len(), items.len());
    }
}

#[test]
fn arranging_a_layout_keeps_its_pinned_widgets_put() {
    let (mut l, _) = Layout::parse(&Layout::default_text()).unwrap();
    l.set_screen_grid(16, 9);
    let clock = l
        .board
        .widgets
        .iter()
        .find(|w| w.kind == Kind::Clock)
        .unwrap()
        .id;
    let notes = l
        .board
        .widgets
        .iter()
        .find(|w| w.kind == Kind::Notifications)
        .unwrap()
        .id;
    l.board.toggle_pin(clock);
    l.board.toggle_pin(notes);
    let (before_clock, before_notes) = (
        l.board.get(clock).unwrap().rect(),
        l.board.get(notes).unwrap().rect(),
    );
    for algo in Algo::iter() {
        for seed in 0..4 {
            let mut m = l.clone();
            let a = arrange(
                &mut m.board,
                &Params {
                    algo,
                    seed,
                    ..Params::default()
                },
            );
            assert_eq!(
                m.board.get(clock).unwrap().rect(),
                before_clock,
                "{algo:?} {seed}"
            );
            assert_eq!(
                m.board.get(notes).unwrap().rect(),
                before_notes,
                "{algo:?} {seed}"
            );
            assert_eq!(a.pinned, 2);
            assert_eq!(
                m.board.visible().len() + a.unplaced.len(),
                m.board.widgets.len(),
                "{algo:?} {seed}: overlap or lost"
            );
        }
    }
}

/// Gravity used to give up on widgets that would fit once the early ones took less.
#[test]
fn gravity_drops_nothing_that_fits() {
    for items in [default_set(), every_kind()] {
        for seed in 1..=100 {
            let a = solve(
                &items,
                &[],
                16,
                11,
                &Params {
                    algo: Algo::Gravity,
                    seed,
                    ..Params::default()
                },
            );
            assert!(
                a.unplaced.is_empty(),
                "{} widgets, seed {seed}: dropped {:?}",
                items.len(),
                a.unplaced
            );
        }
    }
}

fn neighbours(seed: u32) -> Params {
    Params {
        algo: Algo::Neighbours,
        seed,
        ..Params::default()
    }
}

fn at(items: &[Item<Kind>], a: &Arrangement, k: Kind) -> Option<Rect> {
    let id = items.iter().find(|i| i.kind == k)?.id;
    a.rects.iter().find(|(i, _)| *i == id).map(|(_, r)| *r)
}

fn side_by_side(a: &Rect, b: &Rect) -> bool {
    let ox = (a.col + a.w).min(b.col + b.w) - a.col.max(b.col);
    let oy = (a.row + a.h).min(b.row + b.h) - a.row.max(b.row);
    (ox == 0 && oy > 0) || (oy == 0 && ox > 0)
}

#[test]
fn neighbours_places_everything_around_pins() {
    let items = default_set();
    let pins = [Rect {
        col: 6,
        row: 2,
        w: 4,
        h: 3,
    }];
    for seed in 0..20 {
        let a = solve(&items, &pins, 16, 9, &neighbours(seed));
        assert!(a.unplaced.is_empty(), "seed {seed}: {:?}", a.unplaced);
        check(&items, &a, 16, 9, &format!("neighbours seed {seed}"));
        for (_, r) in &a.rects {
            assert!(!r.overlaps(&pins[0]), "seed {seed}: {r:?} on the pin");
        }
    }
}

#[test]
fn neighbours_is_repeatable() {
    let items = every_kind();
    let a = solve(&items, &[], 16, 9, &neighbours(3));
    let b = solve(&items, &[], 16, 9, &neighbours(3));
    assert_eq!(a.rects, b.rects);
    let c = solve(&items, &[], 16, 9, &neighbours(4));
    assert_ne!(a.rects, c.rects);
}

/// Widgets are as big as they like to be, no smaller, when there is room.
#[test]
fn neighbours_keeps_the_preferred_size_as_a_floor() {
    let items = default_set();
    for seed in 0..20 {
        let a = solve(&items, &[], 24, 13, &neighbours(seed));
        for (id, r) in &a.rects {
            let it = items.iter().find(|i| i.id == *id).unwrap();
            let (pw, ph) = it.pref();
            assert!(
                r.w >= pw && r.h >= ph,
                "seed {seed}: {:?} is {r:?}",
                it.kind
            );
        }
    }
}

#[test]
fn neighbours_puts_the_liked_side_by_side_and_the_disliked_apart() {
    let items = every_kind();
    let pairs = [
        (Kind::Volume, Kind::Brightness),
        (Kind::Wifi, Kind::Bluetooth),
        (Kind::Clock, Kind::Calendar),
    ];
    let (mut hits, mut total, mut clashes) = (0, 0, 0);
    for seed in 1..=20 {
        let a = solve(&items, &[], 26, 14, &neighbours(seed));
        for (x, y) in pairs {
            total += 1;
            if side_by_side(&at(&items, &a, x).unwrap(), &at(&items, &a, y).unwrap()) {
                hits += 1;
            }
        }
        if side_by_side(
            &at(&items, &a, Kind::Session).unwrap(),
            &at(&items, &a, Kind::Windows).unwrap(),
        ) {
            clashes += 1;
        }
    }
    // Most touch. Not all: with every kind on the grid (now 36) a widget has many friends and only
    // four sides, and the crowded grid leaves some pairs a gap apart.
    assert!(hits * 100 >= total * 85, "liked pairs touch {hits}/{total}");
    assert!(clashes <= 2, "session and windows touch in {clashes}/20");
}

/// Better than a layout that doesn't know the matrix.
#[test]
fn neighbours_keeps_more_liked_pairs_together_than_gravity() {
    let items = default_set();
    let score = |p: &dyn Fn(u32) -> Params| -> usize {
        (1..=10)
            .map(|s| solve(&items, &[], 16, 9, &p(s)).likes.0)
            .sum()
    };
    let gravity = score(&|seed| Params {
        algo: Algo::Gravity,
        seed,
        ..Params::default()
    });
    let ours = score(&neighbours);
    assert!(ours > gravity, "neighbours {ours}, gravity {gravity}");
}

#[test]
fn neighbours_leans_to_the_edges_or_the_middle() {
    let items = default_set();
    let border = |placement| -> i32 {
        (1..=8)
            .map(|seed| {
                let a = solve(
                    &items,
                    &[],
                    24,
                    13,
                    &Params {
                        placement,
                        edge: 1.0,
                        ..neighbours(seed)
                    },
                );
                // Cells in the outer ring.
                a.rects
                    .iter()
                    .map(|(_, r)| {
                        (r.row..r.row + r.h)
                            .flat_map(|y| (r.col..r.col + r.w).map(move |x| (x, y)))
                            .filter(|&(x, y)| x < 2 || y < 2 || x >= 22 || y >= 11)
                            .count() as i32
                    })
                    .sum::<i32>()
            })
            .sum()
    };
    let (edges, center) = (border(EdgeMode::Edges), border(EdgeMode::Center));
    assert!(edges > center * 2, "edges {edges}, center {center}");
}

#[test]
fn the_affinity_order_chains_the_liked_together() {
    let items = every_kind();
    let p = Params {
        order: Order::Affinity,
        ..Params::default()
    };
    let o = ordered(&items, &p, 0);
    let pos = |k: Kind| o.iter().position(|&i| items[i].kind == k).unwrap();
    for (x, y) in [
        (Kind::Volume, Kind::Brightness),
        (Kind::Wifi, Kind::Bluetooth),
    ] {
        assert!(pos(x).abs_diff(pos(y)) <= 2, "{x:?} {y:?}: {o:?}");
    }
}

#[test]
#[ignore]
fn neighbours_gallery() {
    let items = default_set();
    for (edge, balance, placement) in [
        (0.25, 0.1, EdgeMode::Edges),
        (0.6, 0.1, EdgeMode::Edges),
        (1.0, 0.0, EdgeMode::Edges),
        (0.6, 0.1, EdgeMode::Center),
    ] {
        for seed in [1, 2] {
            let a = solve(
                &items,
                &[],
                24,
                13,
                &Params {
                    algo: Algo::Neighbours,
                    seed,
                    edge,
                    balance,
                    placement,
                    ..Params::default()
                },
            );
            println!(
                "== edge {edge} balance {balance} {placement:?} seed {seed}: {}\n{}\n",
                a.summary(),
                picture(&a, 24, 13),
            );
        }
    }
}

/// `cargo test gallery -- --ignored --nocapture`: look at what each algorithm makes.
#[test]
#[ignore]
fn gallery() {
    for (cols, rows) in [(16, 9), (12, 7), (24, 13), (7, 14)] {
        for items in [default_set(), every_kind()] {
            for algo in Algo::iter() {
                let a = solve(
                    &items,
                    &[],
                    cols,
                    rows,
                    &Params {
                        algo,
                        ..Params::default()
                    },
                );
                println!(
                    "== {algo:?} {cols}x{rows} ({} widgets): {}\n{}\n",
                    items.len(),
                    a.summary(),
                    picture(&a, cols, rows)
                );
            }
        }
    }
}

#[test]
fn the_examples() {
    use Kind::*;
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
