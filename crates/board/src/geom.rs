//! Where a tile is and which cells it takes: its bounding [`Rect`], its [`Shape`], and for a tile
//! that isn't a rectangle the [`Mask`] of the cells inside that rectangle it covers, turned the
//! way it faces ([`Turn`]).

use strum::{AsRefStr, EnumString, VariantArray};

/// A tile's rectangle in grid cells. For a tile with a [`Mask`], the rectangle around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub col: i32,
    pub row: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.col < o.col + o.w
            && o.col < self.col + self.w
            && self.row < o.row + o.h
            && o.row < self.row + self.h
    }

    /// Whether it lies within a grid of `cols` x `rows` cells.
    pub fn inside(&self, cols: i32, rows: i32) -> bool {
        self.col >= 0 && self.row >= 0 && self.col + self.w <= cols && self.row + self.h <= rows
    }

    pub fn area(&self) -> i32 {
        self.w * self.h
    }
}

/// A tile's shape. Round tiles are square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, EnumString, AsRefStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Shape {
    #[default]
    Rect,
    Round,
}

impl Shape {
    /// A size this shape can have: round tiles are square, as big as the larger side.
    pub fn fit(self, w: i32, h: i32) -> (i32, i32) {
        match self {
            Shape::Rect => (w, h),
            Shape::Round => (w.max(h), w.max(h)),
        }
    }
}

/// Which way a tile with a fixed footprint faces: turned clockwise by a quarter each step from
/// the way its kind draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, EnumString, AsRefStr, VariantArray)]
#[strum(serialize_all = "kebab-case")]
pub enum Turn {
    #[default]
    R0,
    R90,
    R180,
    R270,
}

impl Turn {
    /// A quarter further clockwise.
    pub fn next(self) -> Turn {
        match self {
            Turn::R0 => Turn::R90,
            Turn::R90 => Turn::R180,
            Turn::R180 => Turn::R270,
            Turn::R270 => Turn::R0,
        }
    }

    /// Whether it lies on its side: width and height swapped.
    pub fn sideways(self) -> bool {
        matches!(self, Turn::R90 | Turn::R270)
    }

    /// The clockwise angle in degrees.
    pub fn degrees(self) -> i32 {
        match self {
            Turn::R0 => 0,
            Turn::R90 => 90,
            Turn::R180 => 180,
            Turn::R270 => 270,
        }
    }

    /// A `w` x `h` size, turned.
    pub fn size(self, (w, h): (i32, i32)) -> (i32, i32) {
        if self.sideways() { (h, w) } else { (w, h) }
    }
}

/// Which cells of a `w` x `h` rectangle a tile covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    pub w: i32,
    pub h: i32,
    /// Row by row.
    cells: Vec<bool>,
}

impl Mask {
    /// From rows of text, `X` (or any other letter but `.` and space) for a covered cell. Rows
    /// shorter than the longest are filled with empty cells.
    pub fn from_rows(rows: &[&str]) -> Mask {
        let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
        let h = rows.len() as i32;
        let mut cells = vec![false; (w * h) as usize];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                cells[y * w as usize + x] = !matches!(c, '.' | ' ');
            }
        }
        Mask { w, h, cells }
    }

    pub fn get(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && self.cells[(y * self.w + x) as usize]
    }

    /// How many cells it covers.
    pub fn count(&self) -> i32 {
        self.cells.iter().filter(|c| **c).count() as i32
    }

    /// Turned clockwise by `turn`.
    pub fn turned(&self, turn: Turn) -> Mask {
        let (w, h) = turn.size((self.w, self.h));
        let mut cells = vec![false; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = match turn {
                    Turn::R0 => (x, y),
                    Turn::R90 => (y, self.h - 1 - x),
                    Turn::R180 => (self.w - 1 - x, self.h - 1 - y),
                    Turn::R270 => (self.w - 1 - y, x),
                };
                cells[(y * w + x) as usize] = self.get(sx, sy);
            }
        }
        Mask { w, h, cells }
    }

    /// The covered cells, (x, y) from the top left.
    pub fn covered(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        (0..self.h).flat_map(move |y| {
            (0..self.w)
                .filter(move |&x| self.get(x, y))
                .map(move |x| (x, y))
        })
    }

    /// The outline of the covered cells as an SVG path in cell units (`M 0 0 L 2 0 …`), one closed
    /// loop per edge ring, for drawing a tile of this footprint.
    pub fn outline(&self) -> String {
        // Every cell side that borders an uncovered cell, directed so the covered cell is on its
        // right (clockwise); then chained into loops end to start.
        let mut edges: Vec<((i32, i32), (i32, i32))> = Vec::new();
        for (x, y) in self.covered() {
            if !self.get(x, y - 1) {
                edges.push(((x, y), (x + 1, y)));
            }
            if !self.get(x + 1, y) {
                edges.push(((x + 1, y), (x + 1, y + 1)));
            }
            if !self.get(x, y + 1) {
                edges.push(((x + 1, y + 1), (x, y + 1)));
            }
            if !self.get(x - 1, y) {
                edges.push(((x, y + 1), (x, y)));
            }
        }
        let mut path = String::new();
        while let Some((start, mut at)) = edges.pop() {
            let mut points = vec![start];
            while at != start {
                let Some(i) = edges.iter().position(|(a, _)| *a == at) else {
                    break;
                };
                let (_, to) = edges.swap_remove(i);
                points.push(at);
                at = to;
            }
            // Corners only: drop points in the middle of a straight run.
            let n = points.len();
            let corner = |i: usize| {
                let (p, c, q) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
                (c.0 - p.0) * (q.1 - c.1) != (c.1 - p.1) * (q.0 - c.0)
            };
            let corners: Vec<(i32, i32)> =
                (0..n).filter(|&i| corner(i)).map(|i| points[i]).collect();
            for (i, (x, y)) in corners.iter().enumerate() {
                if !path.is_empty() || i > 0 {
                    path.push(' ');
                }
                path.push_str(&format!("{} {x} {y}", if i == 0 { 'M' } else { 'L' }));
            }
            path.push_str(" Z");
        }
        path
    }
}

/// The cells a tile takes: its rectangle, and if it isn't all of it, which of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cells {
    pub rect: Rect,

    /// The covered cells inside `rect`, as big as it is; `None`: all of them.
    pub mask: Option<Mask>,
}

impl Cells {
    pub fn rect(rect: Rect) -> Cells {
        Cells { rect, mask: None }
    }

    /// Whether it covers the cell at (`col`, `row`) of the grid.
    pub fn covers(&self, col: i32, row: i32) -> bool {
        let r = &self.rect;
        let (x, y) = (col - r.col, row - r.row);
        x >= 0 && y >= 0 && x < r.w && y < r.h && self.mask.as_ref().is_none_or(|m| m.get(x, y))
    }

    /// Whether the two share a cell.
    pub fn overlaps(&self, o: &Cells) -> bool {
        if !self.rect.overlaps(&o.rect) {
            return false;
        }
        if self.mask.is_none() && o.mask.is_none() {
            return true;
        }
        let (a, b) = (&self.rect, &o.rect);
        let (c0, c1) = (a.col.max(b.col), (a.col + a.w).min(b.col + b.w));
        let (r0, r1) = (a.row.max(b.row), (a.row + a.h).min(b.row + b.h));
        (r0..r1).any(|row| (c0..c1).any(|col| self.covers(col, row) && o.covers(col, row)))
    }

    /// The grid cells it covers.
    pub fn each(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let r = self.rect;
        (r.row..r.row + r.h)
            .flat_map(move |row| (r.col..r.col + r.w).map(move |col| (col, row)))
            .filter(|&(col, row)| self.covers(col, row))
    }

    /// How many cells it covers.
    pub fn area(&self) -> i32 {
        self.mask.as_ref().map_or(self.rect.area(), Mask::count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(m: &Mask) -> Vec<String> {
        (0..m.h)
            .map(|y| {
                (0..m.w)
                    .map(|x| if m.get(x, y) { 'X' } else { '.' })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_quarter_turn_is_clockwise() {
        let l = Mask::from_rows(&["X..", "XXX"]);
        assert_eq!(rows(&l.turned(Turn::R90)), ["XX", "X.", "X."]);
        assert_eq!(rows(&l.turned(Turn::R180)), ["XXX", "..X"]);
        assert_eq!(rows(&l.turned(Turn::R270)), [".X", ".X", "XX"]);
    }

    #[test]
    fn four_quarter_turns_come_back() {
        let m = Mask::from_rows(&["XX.", ".XX", "..X"]);
        let mut t = m.clone();
        let mut turn = Turn::R0;
        for _ in 0..4 {
            turn = turn.next();
            t = t.turned(Turn::R90);
            assert_eq!(t, m.turned(turn));
        }
        assert_eq!(t, m);
    }

    #[test]
    fn nested_ls_do_not_overlap() {
        let l = Mask::from_rows(&["X..", "XXX"]);
        let a = Cells {
            rect: Rect {
                col: 0,
                row: 0,
                w: 3,
                h: 2,
            },
            mask: Some(l.clone()),
        };
        // The same L turned half round, tucked into the first one's empty corner.
        let b = Cells {
            rect: Rect {
                col: 1,
                row: -1,
                w: 3,
                h: 2,
            },
            mask: Some(l.turned(Turn::R180)),
        };
        assert!(a.rect.overlaps(&b.rect));
        assert!(!a.overlaps(&b));
        let c = Cells::rect(Rect {
            col: 2,
            row: 1,
            w: 1,
            h: 1,
        });
        assert!(a.overlaps(&c));
    }

    #[test]
    fn the_outline_follows_the_corners() {
        assert_eq!(Mask::from_rows(&["XX"]).outline().matches('L').count(), 3);
        let l = Mask::from_rows(&["X..", "XXX"]).outline();
        assert_eq!(l.matches('M').count(), 1);
        assert_eq!(l.matches('L').count(), 5, "{l}");
        // A ring has an outer and an inner loop.
        let o = Mask::from_rows(&["XXX", "X.X", "XXX"]).outline();
        assert_eq!(o.matches('M').count(), 2, "{o}");
    }
}
