//! The tiles on the grid: where each is, moving and resizing them with the others making room,
//! fitting them into a grid that changed, and adding them where there is space.
//!
//! A tile is a rectangle of cells, or, for a kind with a [`Footprint::Fixed`], the cells of its
//! footprint inside that rectangle, turned the way it faces. Two tiles may not share a cell.

use crate::{
    ROUND_SIZE,
    geom::{Cells, Mask, Rect, Shape, Turn},
    tile::{Footprint, KindInfo, Tile},
};

impl<K: Tile> KindInfo<K> {
    /// The shape a new instance (or one in the config file without a `shape`) has.
    pub fn initial_shape(&self) -> Shape {
        if self.starts_round {
            Shape::Round
        } else {
            Shape::Rect
        }
    }

    /// The (w, h) of a new instance.
    pub fn new_size(&self) -> (i32, i32) {
        match self.initial_shape() {
            Shape::Rect => self.default_size,
            Shape::Round => (ROUND_SIZE, ROUND_SIZE),
        }
    }
}

/// A tile on the grid.
#[derive(Debug, Clone)]
pub struct Placed<K: Tile> {
    pub id: u32,

    pub kind: K,

    pub shape: Shape,

    /// Which way it faces, for a kind with a fixed footprint (`w` and `h` are already turned).
    pub turn: Turn,

    pub col: i32,

    pub row: i32,

    pub w: i32,

    pub h: i32,

    /// Pinned: it stays where it is. Nothing pushes it aside, [`crate::autolayout`] leaves it
    /// alone and lays the others out around it, and it can't be moved or resized until it is
    /// unpinned.
    pub pinned: bool,

    pub settings: K::Settings,

    /// The label `f` puts on it, if the config chose one (`hint="x"`); else it is its kind's
    /// ([`crate::nav::assign_hints`]).
    pub hint: Option<String>,
}

impl<K: Tile> Placed<K> {
    /// A new one of `kind` at (`col`, `row`), as big as a new one is.
    pub fn new(id: u32, kind: K, col: i32, row: i32) -> Self {
        let (w, h) = kind.info().new_size();
        Placed {
            id,
            kind,
            shape: kind.info().initial_shape(),
            turn: Turn::R0,
            col,
            row,
            w,
            h,
            pinned: false,
            settings: K::Settings::default(),
            hint: None,
        }
    }

    pub fn rect(&self) -> Rect {
        Rect {
            col: self.col,
            row: self.row,
            w: self.w,
            h: self.h,
        }
    }

    /// The cells it takes where it is.
    pub fn cells(&self) -> Cells {
        self.cells_at(self.rect())
    }

    /// The cells it would take at `r`: its footprint, if `r` is as big as that.
    pub fn cells_at(&self, r: Rect) -> Cells {
        let mask = self
            .kind
            .info()
            .mask(self.turn)
            .filter(|m| (m.w, m.h) == (r.w, r.h));
        Cells { rect: r, mask }
    }

    /// The smallest size it may be resized to; round tiles go down to a single cell, and a fixed
    /// footprint doesn't resize at all.
    pub fn min_size(&self) -> (i32, i32) {
        match (self.kind.info().footprint, self.shape) {
            (Footprint::Fixed(_), _) => (self.w, self.h),
            (Footprint::Sized, Shape::Rect) => self.kind.info().min_size,
            (Footprint::Sized, Shape::Round) => (1, 1),
        }
    }

    /// Whether it can be resized at all.
    pub fn resizes(&self) -> bool {
        !self.kind.info().is_fixed()
    }
}

/// The tiles at one moment: see [`Board::snapshot`].
#[derive(Debug, Clone)]
pub struct Snapshot<K: Tile> {
    widgets: Vec<Placed<K>>,
    next_id: u32,
}

/// New rectangles (position, and size if it had to shrink) for the tiles a placement moves.
pub type Reflow = Vec<(u32, Rect)>;

/// What fitting the tiles into a changed grid did ([`Board::refit`]).
#[derive(Debug)]
pub struct Refit<K: Tile> {
    /// How many tiles moved (or shrank).
    pub moved: usize,

    /// The tiles there was no room for, removed from the board, in reading order of where they
    /// were.
    pub evicted: Vec<Placed<K>>,
}

impl<K: Tile> Default for Refit<K> {
    fn default() -> Self {
        Refit {
            moved: 0,
            evicted: Vec::new(),
        }
    }
}

impl<K: Tile> Refit<K> {
    /// Whether the board changed, so it needs saving.
    pub fn changed(&self) -> bool {
        self.moved > 0 || !self.evicted.is_empty()
    }

    /// The toast that tells about removed tiles, if any were.
    pub fn message(&self) -> Option<String> {
        (!self.evicted.is_empty()).then(|| {
            let names: Vec<&str> = self.evicted.iter().map(|p| p.kind.info().title).collect();
            format!("Removed {}: no room", names.join(", "))
        })
    }
}

/// The tiles on a grid of `cols` x `rows` cells.
#[derive(Debug, Clone)]
pub struct Board<K: Tile> {
    /// In the order of the config file: where two overlap, the earlier one shows.
    pub widgets: Vec<Placed<K>>,

    pub cols: i32,

    pub rows: i32,

    /// Whether a tile moved or resized onto others pushes them aside (a dashboard), or only goes
    /// where there is room (a floor, where machines stay where they were put).
    pub pushes: bool,

    pub next_id: u32,
}

impl<K: Tile> Board<K> {
    pub fn new(cols: i32, rows: i32) -> Self {
        Board {
            widgets: Vec::new(),
            cols,
            rows,
            pushes: true,
            next_id: 1,
        }
    }

    /// Tiles shown on the current grid: inside it and not overlapping an earlier one.
    pub fn visible(&self) -> Vec<&Placed<K>> {
        let mut shown: Vec<(&Placed<K>, Cells)> = Vec::new();
        for w in &self.widgets {
            let c = w.cells();
            if self.in_bounds(&c.rect) && shown.iter().all(|(_, o)| !o.overlaps(&c)) {
                shown.push((w, c));
            }
        }
        shown.into_iter().map(|(w, _)| w).collect()
    }

    pub fn hidden_count(&self) -> usize {
        self.widgets.len() - self.visible().len()
    }

    pub fn get(&self, id: u32) -> Option<&Placed<K>> {
        self.widgets.iter().find(|w| w.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Placed<K>> {
        self.widgets.iter_mut().find(|w| w.id == id)
    }

    /// The cells tile `id` would take at `r` (a rectangle, if there is no such tile).
    fn cells_for(&self, id: u32, r: Rect) -> Cells {
        self.get(id).map_or(Cells::rect(r), |p| p.cells_at(r))
    }

    /// Whether `cells` are inside the grid and free of every shown tile but `id`.
    fn is_free(&self, id: u32, cells: &Cells) -> bool {
        cells.rect.w >= 1
            && cells.rect.h >= 1
            && self.in_bounds(&cells.rect)
            && self
                .visible()
                .into_iter()
                .filter(|o| o.id != id)
                .all(|o| !o.cells().overlaps(cells))
    }

    pub fn can_place(&self, id: u32, col: i32, row: i32, w: i32, h: i32) -> bool {
        self.is_free(id, &self.cells_for(id, Rect { col, row, w, h }))
    }

    /// Whether a new tile of `kind`, facing `turn`, fits at (`col`, `row`) without moving
    /// anything.
    pub fn can_add(&self, kind: K, turn: Turn, col: i32, row: i32) -> bool {
        self.is_free(0, &new_cells(kind, turn, col, row))
    }

    fn free_spot(&self, cells: impl Fn(i32, i32) -> Cells, w: i32, h: i32) -> Option<(i32, i32)> {
        (0..=self.rows - h)
            .flat_map(|r| (0..=self.cols - w).map(move |c| (c, r)))
            .find(|&(c, r)| self.is_free(0, &cells(c, r)))
    }

    /// Round tiles are square; switching tries to keep the footprint and falls back to the
    /// largest square that fits.
    pub fn toggle_shape(&mut self, id: u32) -> bool {
        let Some(p) = self.get(id).cloned() else {
            return false;
        };
        if p.pinned {
            return false;
        }
        match p.shape {
            Shape::Rect if !p.kind.info().can_be_round => false,
            Shape::Rect => {
                for d in (1..=p.w.max(p.h)).rev() {
                    if self.can_place(id, p.col, p.row, d, d) {
                        let q = self.get_mut(id).expect("checked");
                        (q.shape, q.w, q.h) = (Shape::Round, d, d);
                        return true;
                    }
                }
                false
            }
            Shape::Round => {
                // Never smaller than the rectangle's minimum: the default size (as wide as the
                // circle was, if wider), else the minimum; where it is if there's room, else
                // pushing the others aside. Without room it stays round.
                let info = p.kind.info();
                let (mw, mh) = info.min_size;
                let (dw, dh) = info.default_size;
                let fit = |w: i32, h: i32| (w.min(self.cols), h.min(self.rows));
                let mut sizes = vec![fit(dw.max(p.w), dh), fit(dw, dh), fit(mw, mh)];
                sizes.dedup();
                sizes.retain(|&(w, h)| w >= mw && h >= mh);
                let at = |w: i32, h: i32| Rect {
                    col: p.col.min(self.cols - w).max(0),
                    row: p.row.min(self.rows - h).max(0),
                    w,
                    h,
                };
                let free = sizes.iter().find(|&&(w, h)| {
                    let r = at(w, h);
                    self.can_place(id, r.col, r.row, w, h)
                });
                let target = match free {
                    Some(&(w, h)) => Some(at(w, h)),
                    None => sizes.iter().map(|&(w, h)| at(w, h)).find(|&r| {
                        let mut trial = self.clone();
                        trial.place_reflow(id, r, (0, 1))
                    }),
                };
                let Some(target) = target else {
                    return false;
                };
                if !self.place_reflow(id, target, (0, 1)) {
                    return false;
                }
                self.get_mut(id).expect("checked").shape = Shape::Rect;
                true
            }
        }
    }

    /// Turn a tile with a fixed footprint a quarter clockwise about its middle, where there is
    /// room for it so (pushing others aside on a board that does); false if it can't turn.
    pub fn turn(&mut self, id: u32) -> bool {
        let Some(p) = self.get(id).cloned() else {
            return false;
        };
        if p.pinned || !p.kind.info().is_fixed() {
            return false;
        }
        let (w, h) = (p.h, p.w);
        let target = Rect {
            col: (p.col + (p.w - w) / 2).clamp(0, (self.cols - w).max(0)),
            row: (p.row + (p.h - h) / 2).clamp(0, (self.rows - h).max(0)),
            w,
            h,
        };
        let mut turned = self.clone();
        turned.get_mut(id).expect("checked").turn = p.turn.next();
        if !turned.place_reflow(id, target, (0, 1)) {
            return false;
        }
        *self = turned;
        true
    }

    pub fn remove(&mut self, id: u32) {
        self.widgets.retain(|w| w.id != id);
    }

    /// The tiles as they are now, to go back to (`u`).
    pub fn snapshot(&self) -> Snapshot<K> {
        Snapshot {
            widgets: self.widgets.clone(),
            next_id: self.next_id,
        }
    }

    /// The tiles as they were in `s`: the ones that went come back with their settings, in their
    /// place in the file. The settings of those that stayed are left as they are now.
    pub fn restore(&mut self, s: Snapshot<K>) {
        let mut widgets = s.widgets;
        for w in &mut widgets {
            if let Some(now) = self.get(w.id) {
                w.settings = now.settings.clone();
            }
        }
        self.widgets = widgets;
        self.next_id = self.next_id.max(s.next_id);
    }

    /// Put tiles at the rectangles given (an arrangement, or what it replaced).
    pub fn set_rects(&mut self, rects: &[(u32, Rect)]) {
        for &(id, r) in rects {
            if let Some(w) = self.get_mut(id) {
                (w.col, w.row, w.w, w.h) = (r.col, r.row, r.w, r.h);
            }
        }
    }

    /// Move tiles out of the grid, to the right of it, where they are hidden but kept.
    pub fn park(&mut self, ids: &[u32]) {
        let col = self.cols;
        for &id in ids {
            if let Some(w) = self.get_mut(id) {
                (w.col, w.row) = (col, 0);
            }
        }
    }

    /// Add a tile at the first free spot, shrinking towards its minimum size if needed.
    pub fn add(&mut self, kind: K) -> Option<u32> {
        let id = self.next_id;
        let info = kind.info();
        let shape = info.initial_shape();
        let (dw, dh) = info.new_size();
        let (mw, mh) = match (info.footprint, shape) {
            (Footprint::Fixed(_), _) => (dw, dh),
            (Footprint::Sized, Shape::Rect) => info.min_size,
            (Footprint::Sized, Shape::Round) => (1, 1),
        };
        let mut sizes = vec![(dw, dh)];
        let (mut w, mut h) = (dw, dh);
        while w > mw || h > mh {
            if shape == Shape::Round {
                (w, h) = (w - 1, h - 1);
                sizes.push((w, h));
                continue;
            }
            if w > mw && w >= h {
                w -= 1;
            } else if h > mh {
                h -= 1;
            } else {
                w -= 1;
            }
            sizes.push((w, h));
        }
        for (w, h) in sizes {
            let cells = |col, row| {
                let mut c = new_cells(kind, Turn::R0, col, row);
                (c.rect.w, c.rect.h) = (w, h);
                c.mask = c.mask.filter(|m| (m.w, m.h) == (w, h));
                c
            };
            if let Some((col, row)) = self.free_spot(cells, w, h) {
                let mut p = Placed::new(id, kind, col, row);
                (p.w, p.h) = (w, h);
                self.widgets.push(p);
                self.next_id += 1;
                return Some(id);
            }
        }
        None
    }

    /// Add a tile of its default size at a spot, facing `turn`, pushing others aside (on a board
    /// that does).
    pub fn add_at(&mut self, kind: K, turn: Turn, col: i32, row: i32) -> Option<u32> {
        let cells = new_cells(kind, turn, col, row);
        let moves = self.reflow_cells(0, &cells, (0, 1))?;
        self.apply_reflow(&moves);
        let id = self.next_id;
        self.next_id += 1;
        let mut p = Placed::new(id, kind, col, row);
        p.turn = turn;
        (p.w, p.h) = (cells.rect.w, cells.rect.h);
        self.widgets.push(p);
        Some(id)
    }

    /// The tiles other than `id` that can be pushed aside: not the pinned ones.
    fn others(&self, id: u32) -> Vec<(u32, Rect)> {
        self.visible()
            .into_iter()
            .filter(|w| w.id != id && !w.pinned)
            .map(|w| (w.id, w.rect()))
            .collect()
    }

    /// Where the pinned tiles (but `id`) are: what nothing may be pushed onto.
    pub fn pins(&self, id: u32) -> Vec<Rect> {
        self.visible()
            .into_iter()
            .filter(|w| w.id != id && w.pinned)
            .map(Placed::rect)
            .collect()
    }

    pub fn is_pinned(&self, id: u32) -> bool {
        self.get(id).is_some_and(|p| p.pinned)
    }

    /// Pin a tile, or let go of it; the new state.
    pub fn toggle_pin(&mut self, id: u32) -> Option<bool> {
        let p = self.get_mut(id)?;
        p.pinned = !p.pinned;
        Some(p.pinned)
    }

    fn in_bounds(&self, r: &Rect) -> bool {
        r.inside(self.cols, self.rows)
    }

    /// Make room for tile `id` (0 for one being added) at `target`, moving others as little as
    /// possible. Modeled on Android's Launcher3 reorder: first try pushing every tile in the way
    /// in one direction (cascading into whatever it hits), for each of the four directions; then
    /// try moving each one to its nearest free spot. The solution that moves the fewest cells
    /// wins; `prefer` (a direction, e.g. the drag direction) breaks ties.
    ///
    /// On a board that doesn't push, only a free target has room, and nothing moves. Pushing goes
    /// by rectangles: a tile with a footprint of its own is pushed as its whole rectangle.
    pub fn reflow(&self, id: u32, target: Rect, prefer: (i32, i32)) -> Option<Reflow> {
        self.reflow_cells(id, &self.cells_for(id, target), prefer)
    }

    fn reflow_cells(&self, id: u32, cells: &Cells, prefer: (i32, i32)) -> Option<Reflow> {
        let target = cells.rect;
        if !self.in_bounds(&target) || self.is_pinned(id) {
            return None;
        }
        let shown: Vec<&Placed<K>> = self.visible().into_iter().filter(|w| w.id != id).collect();
        // Pinned tiles are walls: not even a tile being placed goes through them.
        if shown.iter().any(|w| w.pinned && w.cells().overlaps(cells)) {
            return None;
        }
        if shown.iter().all(|w| !w.cells().overlaps(cells)) {
            return Some(Vec::new());
        }
        if !self.pushes {
            return None;
        }
        let pins = self.pins(id);
        let others = self.others(id);
        let mut dirs = [(0, 1), (1, 0), (-1, 0), (0, -1)];
        dirs.sort_by_key(|d| if *d == prefer { 0 } else { 1 });
        let mut candidates: Vec<Vec<(u32, Rect)>> = dirs
            .iter()
            .filter_map(|d| self.push(&others, &pins, target, *d))
            .collect();
        candidates.extend(self.nearest_free(&others, &pins, target));
        if candidates.is_empty() {
            // Crowded grid: nothing slides into place; search for a proper re-pack.
            candidates.extend(self.repack(&others, &pins, target));
        }
        let orig = |id: u32| others.iter().find(|(o, _)| *o == id).map(|(_, r)| *r);
        // Cells moved, plus a stiff price for every cell a tile had to give up.
        let cost = |sol: &Vec<(u32, Rect)>| -> i32 {
            sol.iter()
                .map(|(i, r)| {
                    orig(*i)
                        .map(|o| {
                            (o.col - r.col).abs()
                                + (o.row - r.row).abs()
                                + 4 * (o.w * o.h - r.w * r.h)
                        })
                        .unwrap_or(0)
                })
                .sum()
        };
        // min_by_key keeps the first of equal costs, i.e. the preferred direction.
        let best = candidates.into_iter().min_by_key(cost)?;
        Some(
            best.into_iter()
                .filter(|(i, r)| orig(*i) != Some(*r))
                .collect(),
        )
    }

    /// A packer's view of tile `id` at `r`: how small it may get, and its footprint.
    fn movable(&self, id: u32, r: Rect) -> Item {
        let p = self.get(id);
        let (mw, mh) = p.map_or((r.w, r.h), Placed::min_size);
        Item {
            id,
            orig: r,
            min_w: mw.min(r.w),
            min_h: mh.min(r.h),
            round: p.is_some_and(|p| p.shape == Shape::Round),
            mask: p.and_then(|p| p.cells_at(r).mask),
        }
    }

    /// The general case, for tiles of any size and full grids: free the tiles in the way, and if
    /// they can't be re-placed, also the next-nearest ones. Each set is re-packed by a bounded
    /// search that keeps tiles close to where they were; on a full grid it first tries an exact
    /// re-tiling, then lets displaced tiles shrink towards their minimum size.
    fn repack(
        &self,
        others: &[(u32, Rect)],
        pins: &[Rect],
        target: Rect,
    ) -> Option<Vec<(u32, Rect)>> {
        let deadline = web_time::Instant::now() + std::time::Duration::from_millis(25);
        let center = |r: &Rect| (2 * r.col + r.w, 2 * r.row + r.h);
        let tc = center(&target);
        let mut order: Vec<usize> = (0..others.len()).collect();
        order.sort_by_key(|&i| {
            let r = &others[i].1;
            let c = center(r);
            (
                !r.overlaps(&target),
                (c.0 - tc.0).abs() + (c.1 - tc.1).abs(),
            )
        });
        let first = others
            .iter()
            .filter(|(_, r)| r.overlaps(&target))
            .count()
            .max(1);
        let mut ks: Vec<usize> = [0, 1, 2, 4, 7, 11]
            .iter()
            .map(|d| first + d)
            .filter(|k| *k < others.len())
            .collect();
        ks.push(others.len());
        let total = self.cols * self.rows;
        for k in ks {
            if web_time::Instant::now() > deadline {
                break;
            }
            let movable: Vec<Item> = order[..k]
                .iter()
                .map(|&i| self.movable(others[i].0, others[i].1))
                .collect();
            let blocked: Vec<Rect> = std::iter::once(target)
                .chain(pins.iter().copied())
                .chain(order[k..].iter().map(|&i| others[i].1))
                .collect();
            let free = total - blocked.iter().map(|r| r.w * r.h).sum::<i32>();
            let need: i32 = movable.iter().map(|m| m.orig.w * m.orig.h).sum();
            let need_min: i32 = movable.iter().map(|m| m.min_w * m.min_h).sum();
            if free < need_min {
                continue;
            }
            let mut occ = Occupancy::new(self.cols, self.rows);
            for b in &blocked {
                occ.set(b, true);
            }
            let rects: Vec<(u32, Rect)> = movable.iter().map(|m| (m.id, m.orig)).collect();
            let mut budget = 1500;
            if free == need
                && let Some(placed) = occ.tile(&rects, &mut budget)
            {
                return Some(merge(others, placed));
            }
            if free >= need {
                let mut budget = 2000;
                if let Some(placed) = occ.pack(&rects, &mut budget) {
                    return Some(merge(others, placed));
                }
            }
            let mut budget = 3000;
            if let Some(placed) = occ.pack_shrinking(&movable, &mut budget, deadline) {
                return Some(self.regrow(target, pins, merge(others, placed)));
            }
        }
        None
    }

    /// After shrinking, let tiles grow back towards their original size into free space around
    /// them (never into anything else).
    fn regrow(&self, target: Rect, pins: &[Rect], mut pos: Vec<(u32, Rect)>) -> Vec<(u32, Rect)> {
        loop {
            let mut grew = false;
            for i in 0..pos.len() {
                let (id, cur) = pos[i];
                let Some(p) = self.get(id) else { continue };
                if cur.w * cur.h >= p.w * p.h || !p.resizes() {
                    continue;
                }
                let mut occ = Occupancy::new(self.cols, self.rows);
                occ.set(&target, true);
                for r in pins {
                    occ.set(r, true);
                }
                for (j, (_, r)) in pos.iter().enumerate() {
                    if j != i {
                        occ.set(r, true);
                    }
                }
                let item = Item {
                    id,
                    orig: Rect {
                        w: p.w,
                        h: p.h,
                        ..cur
                    },
                    min_w: cur.w,
                    min_h: cur.h,
                    round: p.shape == Shape::Round,
                    mask: None,
                };
                // Bigger sizes first; any placement that still covers where it is now.
                let better = item
                    .sizes()
                    .into_iter()
                    .filter(|(w, h)| w * h > cur.w * cur.h)
                    .find_map(|(w, h)| {
                        ((cur.row + cur.h - h).max(0)..=cur.row)
                            .flat_map(|row| {
                                ((cur.col + cur.w - w).max(0)..=cur.col).map(move |col| Rect {
                                    col,
                                    row,
                                    w,
                                    h,
                                })
                            })
                            .find(|r| occ.fits(r))
                    });
                if let Some(r) = better {
                    pos[i].1 = r;
                    grew = true;
                }
            }
            if !grew {
                return pos;
            }
        }
    }

    /// Push everything overlapping `target` in direction `d`; pushed tiles push what they hit.
    fn push(
        &self,
        others: &[(u32, Rect)],
        pins: &[Rect],
        target: Rect,
        d: (i32, i32),
    ) -> Option<Vec<(u32, Rect)>> {
        let mut pos: Vec<(u32, Rect)> = others.to_vec();
        let mut fixed: Vec<Rect> = vec![target];
        let mut settled = vec![false; pos.len()];
        let mut queue = vec![target];
        while let Some(obstacle) = queue.pop() {
            for i in 0..pos.len() {
                if settled[i] || !pos[i].1.overlaps(&obstacle) {
                    continue;
                }
                let mut r = pos[i].1;
                // Step past every fixed rect it overlaps, along the push direction. A pinned
                // tile in the way ends the push: nothing is shoved onto or over it.
                loop {
                    if pins.iter().any(|p| p.overlaps(&r)) {
                        return None;
                    }
                    let Some(f) = fixed.iter().find(|f| f.overlaps(&r)) else {
                        break;
                    };
                    match d {
                        (0, 1) => r.row = f.row + f.h,
                        (0, -1) => r.row = f.row - r.h,
                        (1, 0) => r.col = f.col + f.w,
                        _ => r.col = f.col - r.w,
                    }
                    if !self.in_bounds(&r) {
                        return None;
                    }
                }
                pos[i].1 = r;
                settled[i] = true;
                fixed.push(r);
                queue.push(r);
            }
        }
        Some(pos)
    }

    /// Move each tile overlapping `target` to the free spot closest to where it was.
    fn nearest_free(
        &self,
        others: &[(u32, Rect)],
        pins: &[Rect],
        target: Rect,
    ) -> Option<Vec<(u32, Rect)>> {
        let mut pos: Vec<(u32, Rect)> = others.to_vec();
        let mut displaced: Vec<usize> = (0..pos.len())
            .filter(|&i| pos[i].1.overlaps(&target))
            .collect();
        // Big ones first: they are the hardest to fit.
        displaced.sort_by_key(|&i| -(pos[i].1.w * pos[i].1.h));
        // Everything that stays put, plus the newcomer, plus displaced tiles once re-placed.
        let mut blocked: Vec<Rect> = std::iter::once(target)
            .chain(pins.iter().copied())
            .chain(
                pos.iter()
                    .enumerate()
                    .filter(|(j, _)| !displaced.contains(j))
                    .map(|(_, (_, r))| *r),
            )
            .collect();
        for &i in &displaced {
            let orig = pos[i].1;
            let mut best: Option<(i32, Rect)> = None;
            for row in 0..=self.rows - orig.h {
                for col in 0..=self.cols - orig.w {
                    let r = Rect { col, row, ..orig };
                    if blocked.iter().any(|b| b.overlaps(&r)) {
                        continue;
                    }
                    let dist = (col - orig.col).abs() + (row - orig.row).abs();
                    if best.is_none_or(|(d, _)| dist < d) {
                        best = Some((dist, r));
                    }
                }
            }
            let r = best?.1;
            pos[i].1 = r;
            blocked.push(r);
        }
        Some(pos)
    }

    /// Make every tile show on the current grid, after it changed. Tiles that do show stay where
    /// they are. The others (outside the grid, or under one listed earlier) move into the free
    /// space: first all together by the bounded packing search (which may shrink them towards
    /// their minimum size, then lets them grow back); if that finds nothing, one by one in
    /// reading order of where they were, each to the free spot nearest its old one at the
    /// biggest size that fits anywhere. Tiles that don't fit even at their minimum size are
    /// removed.
    pub fn refit(&mut self) -> Refit<K> {
        let shown: Vec<u32> = self.visible().iter().map(|w| w.id).collect();
        let mut occ = Occupancy::new(self.cols, self.rows);
        let mut misfits = Vec::new();
        for p in &self.widgets {
            if shown.contains(&p.id) {
                occ.set_cells(&p.cells(), true);
            } else {
                misfits.push(self.movable(p.id, p.rect()));
            }
        }
        if misfits.is_empty() {
            return Refit::default();
        }
        misfits.sort_by_key(|m| (m.orig.row, m.orig.col));
        let deadline = web_time::Instant::now() + std::time::Duration::from_millis(50);
        let mut budget = 5000;
        let mut evicted = Vec::new();
        let moves = match occ.pack_shrinking(&misfits, &mut budget, deadline) {
            Some(placed) => {
                let all = self
                    .widgets
                    .iter()
                    .map(|p| (p.id, p.rect()))
                    .collect::<Vec<_>>();
                let none = Rect::default();
                let mut pos = self.regrow(none, &[], merge(&all, placed));
                pos.retain(|(id, _)| !shown.contains(id));
                pos
            }
            None => {
                let mut moves = Vec::new();
                for m in &misfits {
                    let near = (m.orig.col, m.orig.row);
                    match m
                        .sizes()
                        .into_iter()
                        .find_map(|(w, h)| occ.nearest(w, h, m.mask.as_ref(), near))
                    {
                        Some(r) => {
                            occ.set_cells(&m.cells_at(r), true);
                            moves.push((m.id, r));
                        }
                        None => evicted.push(m.id),
                    }
                }
                moves
            }
        };
        self.apply_reflow(&moves);
        let evicted: Vec<Placed<K>> = evicted
            .iter()
            .filter_map(|id| self.get(*id).cloned())
            .collect();
        self.widgets
            .retain(|w| evicted.iter().all(|e| e.id != w.id));
        Refit {
            moved: moves.len(),
            evicted,
        }
    }

    /// Apply a reflow computed by [`Board::reflow`].
    pub fn apply_reflow(&mut self, moves: &Reflow) {
        for &(id, r) in moves {
            if let Some(p) = self.get_mut(id) {
                (p.col, p.row, p.w, p.h) = (r.col, r.row, r.w, r.h);
            }
        }
    }

    /// Move a tile, pushing others aside.
    pub fn move_reflow(&mut self, id: u32, col: i32, row: i32, prefer: (i32, i32)) -> bool {
        let Some(p) = self.get(id) else { return false };
        let target = Rect {
            col,
            row,
            ..p.rect()
        };
        let Some(moves) = self.reflow(id, target, prefer) else {
            return false;
        };
        self.apply_reflow(&moves);
        let p = self.get_mut(id).expect("checked");
        (p.col, p.row) = (col, row);
        true
    }

    /// Move and resize a tile at once (from the keyboard), pushing others aside; false if there
    /// is no room.
    pub fn place_reflow(&mut self, id: u32, target: Rect, prefer: (i32, i32)) -> bool {
        let Some(moves) = self.reflow(id, target, prefer) else {
            return false;
        };
        self.apply_reflow(&moves);
        let Some(p) = self.get_mut(id) else {
            return false;
        };
        (p.col, p.row, p.w, p.h) = (target.col, target.row, target.w, target.h);
        true
    }

    /// What a resize of tile `id` to `target` comes to: where it ends up (at least its minimum
    /// size, square if round, with the sides the resize left alone staying put) and what makes
    /// room, pushed the way the tile grew. None if there is no room.
    pub fn plan_resize(&self, id: u32, target: Rect) -> Option<(Rect, Reflow)> {
        let p = self.get(id)?;
        let from = p.rect();
        let (w, h) = self.clamp_size(p, target.w, target.h);
        let to = Rect {
            col: if target.col == from.col {
                from.col
            } else {
                target.col + target.w - w
            },
            row: if target.row == from.row {
                from.row
            } else {
                target.row + target.h - h
            },
            w,
            h,
        };
        let prefer = if to.row + to.h > from.row + from.h {
            (0, 1)
        } else if to.row < from.row {
            (0, -1)
        } else if to.col < from.col {
            (-1, 0)
        } else {
            (1, 0)
        };
        Some((to, self.reflow(id, to, prefer)?))
    }

    /// Resize a tile to `target`, pushing others aside; false if there is no room.
    pub fn resize_reflow(&mut self, id: u32, target: Rect) -> bool {
        let Some((to, moves)) = self.plan_resize(id, target) else {
            return false;
        };
        self.apply_reflow(&moves);
        let p = self.get_mut(id).expect("checked");
        (p.col, p.row, p.w, p.h) = (to.col, to.row, to.w, to.h);
        true
    }

    /// The size a resize of `p` to `w` x `h` gives: at least its minimum, square if round, and
    /// for a fixed footprint the size it has.
    pub fn clamp_size(&self, p: &Placed<K>, w: i32, h: i32) -> (i32, i32) {
        if !p.resizes() {
            return (p.w, p.h);
        }
        let (min_w, min_h) = p.min_size();
        p.shape.fit(w.max(min_w), h.max(min_h))
    }
}

/// The cells a new tile of `kind`, facing `turn`, takes at (`col`, `row`).
fn new_cells<K: Tile>(kind: K, turn: Turn, col: i32, row: i32) -> Cells {
    let info = kind.info();
    let (w, h) = turn.size(info.new_size());
    Cells {
        rect: Rect { col, row, w, h },
        mask: info.mask(turn),
    }
}

/// A tile the packer may move, and how small it may get.
#[derive(Debug, Clone)]
struct Item {
    id: u32,
    orig: Rect,
    min_w: i32,
    min_h: i32,
    round: bool,
    /// Its footprint, at its own size only (it has no other).
    mask: Option<Mask>,
}

impl Item {
    /// Sizes to try, the original first, then smaller ones by decreasing area.
    fn sizes(&self) -> Vec<(i32, i32)> {
        let mut v: Vec<(i32, i32)> = if self.round {
            (self.min_w..=self.orig.w).rev().map(|d| (d, d)).collect()
        } else {
            (self.min_w..=self.orig.w)
                .flat_map(|w| (self.min_h..=self.orig.h).map(move |h| (w, h)))
                .collect()
        };
        v.sort_by_key(|(w, h)| (-(w * h), (w - self.orig.w).abs() + (h - self.orig.h).abs()));
        v
    }

    fn cells_at(&self, r: Rect) -> Cells {
        Cells {
            rect: r,
            mask: self.mask.clone().filter(|m| (m.w, m.h) == (r.w, r.h)),
        }
    }
}

fn merge(others: &[(u32, Rect)], placed: Vec<(u32, Rect)>) -> Vec<(u32, Rect)> {
    let mut pos = others.to_vec();
    for (id, r) in placed {
        if let Some(p) = pos.iter_mut().find(|(i, _)| *i == id) {
            p.1 = r;
        }
    }
    pos
}

/// Which grid cells are taken; used by the packing searches.
struct Occupancy {
    cols: i32,
    rows: i32,
    cells: Vec<bool>,
}

impl Occupancy {
    fn new(cols: i32, rows: i32) -> Self {
        Self {
            cols,
            rows,
            cells: vec![false; (cols * rows).max(0) as usize],
        }
    }

    fn set(&mut self, r: &Rect, v: bool) {
        self.set_cells(&Cells::rect(*r), v);
    }

    fn set_cells(&mut self, c: &Cells, v: bool) {
        for (col, row) in c.each() {
            if (0..self.cols).contains(&col) && (0..self.rows).contains(&row) {
                self.cells[(row * self.cols + col) as usize] = v;
            }
        }
    }

    fn fits(&self, r: &Rect) -> bool {
        self.fits_cells(&Cells::rect(*r))
    }

    fn fits_cells(&self, c: &Cells) -> bool {
        c.rect.inside(self.cols, self.rows)
            && c.each()
                .all(|(col, row)| !self.cells[(row * self.cols + col) as usize])
    }

    fn free(&self) -> i32 {
        self.cells.iter().filter(|c| !**c).count() as i32
    }

    /// The free `w` x `h` spot closest to `near` (a top-left corner, which may lie outside the
    /// grid), for a tile with the footprint `mask` if it has one; the first in reading order
    /// among equally close ones.
    fn nearest(&self, w: i32, h: i32, mask: Option<&Mask>, near: (i32, i32)) -> Option<Rect> {
        let mask = mask.filter(|m| (m.w, m.h) == (w, h));
        (0..=self.rows - h)
            .flat_map(|row| (0..=self.cols - w).map(move |col| Rect { col, row, w, h }))
            .filter(|r| {
                self.fits_cells(&Cells {
                    rect: *r,
                    mask: mask.cloned(),
                })
            })
            .min_by_key(|r| (r.col - near.0).abs() + (r.row - near.1).abs())
    }

    /// Place every item somewhere free, biggest first, each as close to its old spot as possible;
    /// backtracks within `budget` steps.
    fn pack(&mut self, items: &[(u32, Rect)], budget: &mut u32) -> Option<Vec<(u32, Rect)>> {
        let mut items = items.to_vec();
        items.sort_by_key(|(_, r)| -(r.w * r.h));
        let mut out = Vec::with_capacity(items.len());
        self.pack_from(&items, 0, &mut out, budget).then_some(out)
    }

    fn pack_from(
        &mut self,
        items: &[(u32, Rect)],
        i: usize,
        out: &mut Vec<(u32, Rect)>,
        budget: &mut u32,
    ) -> bool {
        let Some(&(id, orig)) = items.get(i) else {
            return true;
        };
        let rest: i32 = items[i..].iter().map(|(_, r)| r.w * r.h).sum();
        if rest > self.free() {
            return false;
        }
        let mut spots: Vec<Rect> = (0..=self.rows - orig.h)
            .flat_map(|row| (0..=self.cols - orig.w).map(move |col| Rect { col, row, ..orig }))
            .filter(|r| self.fits(r))
            .collect();
        spots.sort_by_key(|r| (r.col - orig.col).abs() + (r.row - orig.row).abs());
        for r in spots.into_iter().take(24) {
            if *budget == 0 {
                return false;
            }
            *budget -= 1;
            self.set(&r, true);
            out.push((id, r));
            if self.pack_from(items, i + 1, out, budget) {
                return true;
            }
            out.pop();
            self.set(&r, false);
        }
        false
    }

    /// Like `pack`, but items may shrink (down to their minimum) when they don't fit otherwise.
    /// An item with a footprint of its own goes only where its covered cells are free.
    fn pack_shrinking(
        &mut self,
        items: &[Item],
        budget: &mut u32,
        deadline: web_time::Instant,
    ) -> Option<Vec<(u32, Rect)>> {
        let mut items = items.to_vec();
        items.sort_by_key(|m| -(m.orig.w * m.orig.h));
        let mut out = Vec::with_capacity(items.len());
        self.shrink_from(&items, 0, &mut out, budget, deadline)
            .then_some(out)
    }

    fn shrink_from(
        &mut self,
        items: &[Item],
        i: usize,
        out: &mut Vec<(u32, Rect)>,
        budget: &mut u32,
        deadline: web_time::Instant,
    ) -> bool {
        let Some(m) = items.get(i) else { return true };
        let rest_min: i32 = items[i..].iter().map(|m| m.min_w * m.min_h).sum();
        if rest_min > self.free() {
            return false;
        }
        for (w, h) in m.sizes() {
            let orig = m.orig;
            let mut spots: Vec<Cells> = (0..=self.rows - h)
                .flat_map(|row| (0..=self.cols - w).map(move |col| Rect { col, row, w, h }))
                .map(|r| m.cells_at(r))
                .filter(|c| self.fits_cells(c))
                .collect();
            spots.sort_by_key(|c| (c.rect.col - orig.col).abs() + (c.rect.row - orig.row).abs());
            for c in spots.into_iter().take(8) {
                if *budget == 0 || web_time::Instant::now() > deadline {
                    return false;
                }
                *budget -= 1;
                self.set_cells(&c, true);
                out.push((m.id, c.rect));
                if self.shrink_from(items, i + 1, out, budget, deadline) {
                    return true;
                }
                out.pop();
                self.set_cells(&c, false);
            }
        }
        false
    }

    /// Fill every free cell exactly with the items (their total area equals the free area).
    /// The first free cell in reading order must be some item's top-left corner, which keeps
    /// the search small; items closest to that cell are tried first.
    fn tile(&mut self, items: &[(u32, Rect)], budget: &mut u32) -> Option<Vec<(u32, Rect)>> {
        let mut used = vec![false; items.len()];
        let mut out = Vec::with_capacity(items.len());
        self.tile_from(items, &mut used, &mut out, budget)
            .then_some(out)
    }

    fn tile_from(
        &mut self,
        items: &[(u32, Rect)],
        used: &mut [bool],
        out: &mut Vec<(u32, Rect)>,
        budget: &mut u32,
    ) -> bool {
        let Some(first) = self.cells.iter().position(|c| !*c) else {
            return used.iter().all(|u| *u);
        };
        let (col, row) = (first as i32 % self.cols, first as i32 / self.cols);
        let mut cand: Vec<usize> = (0..items.len()).filter(|&i| !used[i]).collect();
        cand.sort_by_key(|&i| (items[i].1.col - col).abs() + (items[i].1.row - row).abs());
        let mut tried: Vec<(i32, i32)> = Vec::new();
        for i in cand {
            let (id, orig) = items[i];
            if tried.contains(&(orig.w, orig.h)) {
                continue; // same size as one that already failed here
            }
            tried.push((orig.w, orig.h));
            let r = Rect { col, row, ..orig };
            if !self.fits(&r) {
                continue;
            }
            if *budget == 0 {
                return false;
            }
            *budget -= 1;
            self.set(&r, true);
            used[i] = true;
            out.push((id, r));
            if self.tile_from(items, used, out, budget) {
                return true;
            }
            out.pop();
            used[i] = false;
            self.set(&r, false);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Kind;

    fn rect(col: i32, row: i32, w: i32, h: i32) -> Rect {
        Rect { col, row, w, h }
    }

    /// A board of `cols` x `rows` that doesn't push, the floor planner's kind.
    fn floor(cols: i32, rows: i32) -> Board<Kind> {
        Board {
            pushes: false,
            ..Board::new(cols, rows)
        }
    }

    #[test]
    fn tiling_search_fills_exactly() {
        let mut occ = Occupancy::new(4, 2);
        let items = [
            (1, rect(0, 0, 2, 2)),
            (2, rect(3, 0, 1, 2)),
            (3, rect(0, 0, 1, 2)),
        ];
        let mut budget = 100;
        let placed = occ.tile(&items, &mut budget).unwrap();
        assert_eq!(placed.len(), 3);
        assert_eq!(occ.free(), 0);
    }

    #[test]
    fn two_ls_nest_where_their_rectangles_overlap() {
        let mut b = floor(6, 4);
        let a = b.add_at(Kind::Ell, Turn::R0, 0, 1).unwrap();
        // X..       the first, at (0, 1)
        // XXX
        // The second, turned half round (XXX over ..X), tucked into its empty corner.
        assert!(b.can_add(Kind::Ell, Turn::R180, 1, 0));
        let c = b.add_at(Kind::Ell, Turn::R180, 1, 0).unwrap();
        assert!(b.get(a).unwrap().rect().overlaps(&b.get(c).unwrap().rect()));
        assert_eq!(b.visible().len(), 2, "both show");
        // Not turned, it would cover the first's cells.
        assert!(!b.can_add(Kind::Ell, Turn::R0, 1, 1));
    }

    #[test]
    fn a_board_that_does_not_push_only_places_where_there_is_room() {
        let mut b = floor(6, 3);
        let bar = b.add_at(Kind::Bar, Turn::R0, 0, 0).unwrap();
        let other = b.add_at(Kind::Bar, Turn::R0, 3, 0).unwrap();
        assert!(!b.move_reflow(bar, 1, 0, (1, 0)), "onto the other bar");
        assert_eq!(b.get(other).unwrap().col, 3, "which stays");
        assert!(b.move_reflow(bar, 1, 1, (0, 1)));
        assert_eq!(b.reflow(bar, rect(3, 0, 3, 1), (0, 1)), None);
        assert_eq!(b.reflow(bar, rect(0, 2, 3, 1), (0, 1)), Some(Vec::new()));
        // The same move on a dashboard pushes the other bar aside.
        let mut d = b.clone();
        d.pushes = true;
        assert!(d.move_reflow(bar, 3, 0, (1, 0)));
        assert_ne!(d.get(other).unwrap().rect(), b.get(other).unwrap().rect());
    }

    #[test]
    fn a_quarter_turn_turns_the_footprint_about_its_middle() {
        let mut b = floor(5, 5);
        let bar = b.add_at(Kind::Bar, Turn::R0, 1, 2).unwrap();
        assert!(b.turn(bar));
        let p = b.get(bar).unwrap();
        assert_eq!((p.turn, p.rect()), (Turn::R90, rect(2, 1, 1, 3)));
        // Something in the way: it stays as it is.
        b.add_at(Kind::Bar, Turn::R0, 0, 4).unwrap();
        b.add_at(Kind::Bar, Turn::R0, 0, 0).unwrap();
        assert!(b.turn(bar), "to R180, lying across row 2");
        let before = b.get(bar).unwrap().clone();
        b.add_at(Kind::Bar, Turn::R0, 2, 3).unwrap();
        assert!(!b.turn(bar), "the bar below is in the way");
        assert_eq!(b.get(bar).unwrap().rect(), before.rect());
        assert_eq!(b.get(bar).unwrap().turn, before.turn);
    }

    #[test]
    fn sized_tiles_do_not_turn_and_fixed_ones_do_not_resize() {
        let mut b = floor(8, 8);
        let clock = b.add(Kind::Clock).unwrap();
        assert!(!b.turn(clock));
        let ell = b.add(Kind::Ell).unwrap();
        let p = b.get(ell).unwrap().clone();
        assert!(!p.resizes());
        assert_eq!(b.clamp_size(&p, 6, 6), (3, 2));
        assert!(b.resize_reflow(
            ell,
            Rect {
                w: 6,
                h: 6,
                ..p.rect()
            }
        ));
        assert_eq!(
            b.get(ell).unwrap().rect(),
            p.rect(),
            "a resize is no change"
        );
    }

    #[test]
    fn adding_finds_the_gap_a_footprint_fits() {
        let mut b = floor(4, 2);
        b.add_at(Kind::Bar, Turn::R0, 0, 0).unwrap();
        // X X X .
        // . . . .   the L (X.. over XXX) can't go anywhere: its top-left cell is always taken.
        assert_eq!(b.add(Kind::Ell), None);
        let mut b = floor(4, 2);
        b.add_at(Kind::Bar, Turn::R0, 1, 0).unwrap();
        // . X X X
        // . . . .   but it fits round the bar's left end.
        let ell = b.add(Kind::Ell).unwrap();
        assert_eq!(b.get(ell).unwrap().rect(), rect(0, 0, 3, 2));
    }

    #[test]
    fn refitting_keeps_footprints_apart() {
        let mut b = floor(6, 4);
        b.add_at(Kind::Ell, Turn::R0, 0, 0).unwrap();
        let second = b.add_at(Kind::Ell, Turn::R180, 3, 2).unwrap();
        // The grid shrinks: the second L no longer shows and has to move into the gap.
        (b.cols, b.rows) = (4, 3);
        let refit = b.refit();
        assert!(refit.evicted.is_empty(), "{:?}", refit.evicted);
        let shown = b.visible();
        assert_eq!(shown.len(), 2);
        assert!(!shown[0].cells().overlaps(&shown[1].cells()));
        assert!(b.get(second).unwrap().rect().inside(4, 3));
    }
}
