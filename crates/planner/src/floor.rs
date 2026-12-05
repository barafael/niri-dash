//! The floor in a file: the hall's size and one line per machine.
//!
//! ```kdl
//! floor columns=36 rows=22
//! machine "lathe" col=4 row=2 turn="r90"
//! machine "pillar" col=6 row=7 pinned=#true
//! ```
//!
//! niri-dash keeps its layout through the store in `niri-dash-system`, which knows config.kdl's
//! widgets and nothing that turns; the planner writes its own, smaller file.

use crate::machines::Machine;
use kdl::{KdlDocument, KdlNode};
use niri_dash_board::{Board, Placed, Tile, Turn};
use std::{path::Path, str::FromStr};

/// Reading a floor failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Syntax(#[from] kdl::KdlError),
    #[error("line {line}: {what}")]
    Bad { line: usize, what: String },
}

/// The hall's size when nothing says otherwise: 36 by 22 metres.
pub const HALL: (i32, i32) = (36, 22);

/// A floor that doesn't push: machines stay where they were put.
pub fn empty(cols: i32, rows: i32) -> Board<Machine> {
    Board {
        pushes: false,
        ..Board::new(cols, rows)
    }
}

/// The floor `text` describes.
pub fn parse(text: &str) -> Result<Board<Machine>, Error> {
    let doc: KdlDocument = text.parse()?;
    let int = |n: &KdlNode, key: &str| -> Option<i32> {
        n.get(key)
            .and_then(|v| v.as_integer())
            .and_then(|i| i32::try_from(i).ok())
    };
    let (mut cols, mut rows) = HALL;
    if let Some(f) = doc.get("floor") {
        cols = int(f, "columns").unwrap_or(cols).max(1);
        rows = int(f, "rows").unwrap_or(rows).max(1);
    }
    let mut board = empty(cols, rows);
    for (line, node) in doc.nodes().iter().enumerate() {
        if node.name().value() != "machine" {
            continue;
        }
        let bad = |what: String| Error::Bad {
            line: line + 1,
            what,
        };
        let name = node
            .get(0)
            .and_then(|v| v.as_string())
            .ok_or_else(|| bad("a machine needs a name".into()))?;
        let kind = Machine::from_name(name).ok_or_else(|| bad(format!("no machine `{name}`")))?;
        let turn = match node.get("turn").and_then(|v| v.as_string()) {
            None => Turn::R0,
            Some(t) => {
                Turn::from_str(t).map_err(|_| bad(format!("turn `{t}`: r0, r90, r180 or r270")))?
            }
        };
        let (Some(col), Some(row)) = (int(node, "col"), int(node, "row")) else {
            return Err(bad(format!("{name}: needs col= and row=")));
        };
        let id = board.next_id;
        board.next_id += 1;
        let mut p = Placed::new(id, kind, col, row);
        p.turn = turn;
        (p.w, p.h) = turn.size((p.w, p.h));
        p.pinned = node
            .get("pinned")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        board.widgets.push(p);
    }
    Ok(board)
}

/// The text for `board`.
pub fn render(board: &Board<Machine>) -> String {
    let mut s =
        String::from("// floor-planner: the hall, and one machine per line. A cell is a metre.\n");
    s.push_str(&format!(
        "floor columns={} rows={}\n",
        board.cols, board.rows
    ));
    for p in &board.widgets {
        s.push_str(&format!(
            "machine \"{}\" col={} row={}",
            p.kind.name(),
            p.col,
            p.row
        ));
        if p.turn != Turn::R0 {
            s.push_str(&format!(" turn=\"{}\"", p.turn.as_ref()));
        }
        if p.pinned {
            s.push_str(" pinned=#true");
        }
        s.push('\n');
    }
    s
}

pub fn read(path: &Path) -> Result<Board<Machine>, crate::Error> {
    Ok(parse(&std::fs::read_to_string(path)?)?)
}

pub fn write(path: &Path, board: &Board<Machine>) -> std::io::Result<()> {
    std::fs::write(path, render(board))
}

/// A hall to start from: its columns every six metres, pinned, and one of each machine, laid out
/// by how much material goes between them.
pub fn demo() -> Board<Machine> {
    let mut board = empty(HALL.0, HALL.1);
    for col in (6..HALL.0).step_by(6) {
        for row in [7, 14] {
            if let Some(id) = board.add_at(Machine::Pillar, Turn::R0, col, row) {
                board.toggle_pin(id);
            }
        }
    }
    use Machine::*;
    for kind in [
        Rack, Lathe, Lathe, Mill, Press, RobotCell, Assembly, Conveyor, PaintBooth, Inspection,
    ] {
        board.add(kind);
    }
    niri_dash_board::autolayout::arrange(&mut board, &arrange_params());
    board
}

/// How the planner lays a floor out: neighbours by material flow, with room between them.
pub fn arrange_params() -> niri_dash_board::autolayout::Params {
    niri_dash_board::autolayout::Params {
        algo: niri_dash_board::autolayout::Algo::Neighbours,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_round_trips() {
        let mut b = empty(20, 10);
        let l = b.add_at(Machine::RobotCell, Turn::R90, 0, 0).unwrap();
        let p = b.add_at(Machine::Pillar, Turn::R0, 10, 5).unwrap();
        b.toggle_pin(p);
        let text = render(&b);
        let back = parse(&text).unwrap();
        assert_eq!((back.cols, back.rows), (20, 10));
        let (a, c) = (back.get(l).unwrap(), back.get(p).unwrap());
        assert_eq!(
            (a.kind, a.turn, a.rect()),
            (Machine::RobotCell, Turn::R90, b.get(l).unwrap().rect())
        );
        assert!(c.pinned);
        assert_eq!(render(&back), text);
    }

    #[test]
    fn bad_lines_say_where() {
        let e = parse("floor columns=5 rows=5\nmachine \"crane\" col=0 row=0\n").unwrap_err();
        assert!(e.to_string().contains("line 2"), "{e}");
        assert!(parse("machine \"lathe\" col=0\n").is_err());
        assert!(parse("machine \"lathe\" col=0 row=0 turn=\"r45\"\n").is_err());
    }

    #[test]
    fn the_demo_keeps_every_machine_apart_and_its_pillars_put() {
        let b = demo();
        assert_eq!(b.visible().len(), b.widgets.len(), "all show, none overlap");
        let pillars: Vec<_> = b
            .widgets
            .iter()
            .filter(|p| p.kind == Machine::Pillar)
            .collect();
        assert_eq!(pillars.len(), 10);
        assert!(
            pillars
                .iter()
                .all(|p| p.pinned && p.col % 6 == 0 && (p.row == 7 || p.row == 14))
        );
        for p in &b.widgets {
            assert_eq!(
                p.turn.size(p.kind.info().default_size),
                (p.w, p.h),
                "{p:?} keeps its size"
            );
        }
    }
}
