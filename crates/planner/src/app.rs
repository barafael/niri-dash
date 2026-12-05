//! The planner's window and the floor, glued together: the UI asks, the board answers, and the
//! floor is written to its file after every change.

use crate::{
    MachineInst, MachineKind, PaletteEntry, Planner, floor,
    machines::{Machine, Stage, from_ui, to_ui},
};
use niri_dash_board::{
    Board, Footprint, Mask, Rect, Snapshot, Tile, Turn, autolayout,
    nav::{self, Dir, Picked},
};
use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};

/// The planner, while its window is open.
pub struct App {
    ui: slint::Weak<Planner>,

    board: RefCell<Board<Machine>>,

    machines: Rc<VecModel<MachineInst>>,

    /// The machine the keys and buttons act on (0: none).
    selected: Cell<u32>,

    /// The floor before each change, for `u`.
    history: RefCell<Vec<Snapshot<Machine>>>,

    /// Where the floor is kept, if anywhere.
    file: Option<PathBuf>,

    /// `f` was pressed, and this much of a label typed.
    typed: RefCell<Option<String>>,
}

/// The footprint of `kind` facing `turn`, every cell of it.
fn footprint(kind: Machine, turn: Turn) -> Mask {
    match kind.info().footprint {
        Footprint::Fixed(rows) => Mask::from_rows(rows).turned(turn),
        Footprint::Sized => {
            let (w, h) = turn.size(kind.info().default_size);
            let row = "X".repeat(w as usize);
            Mask::from_rows(&vec![row.as_str(); h as usize])
        }
    }
}

/// A covered cell near the middle of `m`, as the centre of that cell.
fn label_spot(m: &Mask) -> (f32, f32) {
    let cells: Vec<(i32, i32)> = m.covered().collect();
    let n = cells.len().max(1) as f32;
    let (cx, cy) = cells.iter().fold((0.0, 0.0), |(x, y), &(a, b)| {
        (x + a as f32 + 0.5, y + b as f32 + 0.5)
    });
    let (cx, cy) = (cx / n, cy / n);
    let near = |&&(a, b): &&(i32, i32)| {
        let (dx, dy) = (a as f32 + 0.5 - cx, b as f32 + 0.5 - cy);
        ((dx * dx + dy * dy) * 1000.0) as i64
    };
    cells
        .iter()
        .min_by_key(near)
        .map_or((0.5, 0.5), |&(a, b)| (a as f32 + 0.5, b as f32 + 0.5))
}

fn tint(stage: Stage) -> Color {
    let (r, g, b) = match stage {
        Stage::Stock => (0x9a, 0xa3, 0xb5),
        Stage::Machining => (0x7a, 0xa2, 0xf7),
        Stage::Forming => (0xe0, 0xaf, 0x68),
        Stage::Joining => (0xbb, 0x9a, 0xf7),
        Stage::Finishing => (0x9e, 0xce, 0x6a),
        Stage::Building => (0x64, 0x6c, 0x80),
    };
    Color::from_rgb_u8(r, g, b)
}

/// Lines every `step` cells across a `cols` x `rows` hall, as an SVG path in cells.
fn grid_lines(cols: i32, rows: i32, step: i32) -> String {
    let mut s = String::new();
    for c in (step..cols).step_by(step as usize) {
        s.push_str(&format!("M {c} 0 L {c} {rows} "));
    }
    for r in (step..rows).step_by(step as usize) {
        s.push_str(&format!("M 0 {r} L {cols} {r} "));
    }
    s
}

impl App {
    /// The planner on `ui`, showing `board`, keeping it in `file`.
    pub fn new(ui: &Planner, board: Board<Machine>, file: Option<PathBuf>) -> Rc<App> {
        let machines = Rc::new(VecModel::<MachineInst>::default());
        ui.set_machines(ModelRc::from(machines.clone()));
        let palette: Vec<PaletteEntry> = Machine::ALL
            .iter()
            .map(|&k| {
                let m = footprint(k, Turn::R0);
                PaletteEntry {
                    kind: to_ui(k),
                    title: k.info().title.into(),
                    description: k.info().description.into(),
                    outline: m.outline().into(),
                    w: m.w,
                    h: m.h,
                }
            })
            .collect();
        ui.set_palette(ModelRc::new(VecModel::from(palette)));
        ui.set_cols(board.cols);
        ui.set_rows(board.rows);
        ui.set_lines_1(grid_lines(board.cols, board.rows, 1).into());
        ui.set_lines_5(grid_lines(board.cols, board.rows, 5).into());
        let app = Rc::new(App {
            ui: ui.as_weak(),
            board: RefCell::new(board),
            machines,
            selected: Cell::new(0),
            history: RefCell::default(),
            file,
            typed: RefCell::default(),
        });
        wire(&app, ui);
        app.sync();
        app
    }

    fn ui(&self) -> Planner {
        self.ui.upgrade().expect("ui alive")
    }

    pub fn board(&self) -> std::cell::Ref<'_, Board<Machine>> {
        self.board.borrow()
    }

    pub fn selected(&self) -> u32 {
        self.selected.get()
    }

    fn say(&self, text: impl Into<slint::SharedString>) {
        self.ui().set_status(text.into());
    }

    /// Show the floor as the board has it.
    fn sync(&self) {
        let board = self.board.borrow();
        let shown = board.visible();
        let hints = nav::assign_hints(
            &shown
                .iter()
                .map(|p| (p.id, p.kind, p.hint.as_deref()))
                .collect::<Vec<_>>(),
        );
        let rows: Vec<MachineInst> = shown
            .iter()
            .zip(hints)
            .map(|(p, hint)| {
                let m = footprint(p.kind, p.turn);
                let (lx, ly) = label_spot(&m);
                MachineInst {
                    id: p.id as i32,
                    kind: to_ui(p.kind),
                    title: p.kind.info().title.into(),
                    hint: hint.into(),
                    col: p.col,
                    row: p.row,
                    w: p.w,
                    h: p.h,
                    turn: p.turn.degrees() / 90,
                    outline: m.outline().into(),
                    label_x: lx,
                    label_y: ly,
                    tint: tint(p.kind.info().group),
                    pinned: p.pinned,
                }
            })
            .collect();
        if !shown.iter().any(|p| p.id == self.selected.get()) {
            self.selected.set(0);
        }
        drop(board);
        self.machines.set_vec(rows);
        let ui = self.ui();
        ui.set_selected(self.selected.get() as i32);
        let typed = self.typed.borrow();
        ui.set_hinting(typed.is_some());
        ui.set_hint_typed(typed.clone().unwrap_or_default().into());
    }

    /// Change the floor with `f`; if it did (true), keep what it was for `u`, show and save it.
    fn change(&self, what: &str, f: impl FnOnce(&mut Board<Machine>) -> bool) -> bool {
        let before = self.board.borrow().snapshot();
        let done = f(&mut self.board.borrow_mut());
        if done {
            self.history.borrow_mut().push(before);
            self.save();
        } else {
            self.say(format!("Can't {what} there: no room."));
        }
        self.sync();
        done
    }

    fn save(&self) {
        if let Some(path) = &self.file
            && let Err(e) = floor::write(path, &self.board.borrow())
        {
            self.say(format!("Saving {}: {e}", path.display()));
        }
    }

    pub fn select(&self, id: u32) {
        self.selected.set(id);
        if let Some(p) = self.board.borrow().get(id) {
            self.say(format!(
                "{} at {}, {} m{}{}",
                p.kind.info().title,
                p.col,
                p.row,
                if p.turn == Turn::R0 {
                    String::new()
                } else {
                    format!(", turned {}°", p.turn.degrees())
                },
                if p.pinned { ", pinned" } else { "" }
            ));
        }
        self.sync();
    }

    pub fn add(&self, kind: Machine) -> Option<u32> {
        let mut added = None;
        let done = self.change("add it", |b| {
            added = b.add(kind);
            if kind == Machine::Pillar
                && let Some(id) = added
            {
                b.toggle_pin(id);
            }
            added.is_some()
        });
        if let Some(id) = added.filter(|_| done) {
            self.select(id);
        }
        added
    }

    pub fn turn(&self) -> bool {
        let id = self.selected.get();
        let turned = self.change("turn it", |b| b.turn(id));
        if turned {
            self.select(id);
        }
        turned
    }

    pub fn move_to(&self, id: u32, col: i32, row: i32) -> bool {
        let moved = self.change("put it", |b| b.move_reflow(id, col, row, (0, 0)));
        if moved {
            self.select(id);
        }
        moved
    }

    pub fn can_move(&self, id: u32, col: i32, row: i32) -> bool {
        let b = self.board.borrow();
        b.get(id)
            .is_some_and(|p| !p.pinned && b.can_place(id, col, row, p.w, p.h))
    }

    pub fn pin(&self) {
        let id = self.selected.get();
        self.change("pin it", |b| b.toggle_pin(id).is_some());
        self.select(id);
    }

    pub fn remove(&self) {
        let id = self.selected.get();
        self.change("remove it", |b| {
            let there = b.get(id).is_some();
            b.remove(id);
            there
        });
    }

    pub fn arrange(&self) {
        let mut summary = String::new();
        self.change("arrange", |b| {
            summary = autolayout::arrange(b, &floor::arrange_params()).summary();
            true
        });
        self.say(format!("Arranged: {summary}"));
    }

    pub fn undo(&self) {
        let Some(s) = self.history.borrow_mut().pop() else {
            self.say("Nothing to undo.");
            return;
        };
        self.board.borrow_mut().restore(s);
        self.save();
        self.sync();
    }

    /// The machine next to the selected one in `dir`, or the top-left one.
    fn step(&self, dir: Dir) {
        let tiles: Vec<(u32, Rect)> = self
            .board
            .borrow()
            .visible()
            .iter()
            .map(|p| (p.id, p.rect()))
            .collect();
        let rects: Vec<Rect> = tiles.iter().map(|t| t.1).collect();
        let next = match tiles.iter().position(|t| t.0 == self.selected.get()) {
            Some(from) => nav::neighbor(&rects, from, dir).map(|i| tiles[i].0),
            None => nav::start(&tiles, 0),
        };
        if let Some(id) = next {
            self.select(id);
        }
    }

    /// Move the selected machine a cell in `dir`.
    fn nudge(&self, dir: Dir) {
        let id = self.selected.get();
        let Some(p) = self.board.borrow().get(id).cloned() else {
            return;
        };
        let (dc, dr) = match dir {
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
        };
        self.move_to(id, p.col + dc, p.row + dr);
    }

    /// A key: whether it did something.
    pub fn key(&self, text: &str) -> bool {
        const ESCAPE: &str = "\u{1b}";
        const BACKSPACE: &str = "\u{8}";
        const DELETE: &str = "\u{7f}";
        let typing = self.typed.borrow().clone();
        if let Some(mut typed) = typing {
            match text {
                ESCAPE => *self.typed.borrow_mut() = None,
                BACKSPACE => {
                    typed.pop();
                    *self.typed.borrow_mut() = Some(typed);
                }
                t if t.chars().all(|c| c.is_ascii_alphanumeric()) && !t.is_empty() => {
                    typed.push_str(t);
                    let labels: Vec<String> =
                        self.machines.iter().map(|m| m.hint.to_string()).collect();
                    match nav::pick(&labels, &typed) {
                        Picked::Tile(i) => {
                            *self.typed.borrow_mut() = None;
                            let id = self.machines.iter().nth(i).map_or(0, |m| m.id as u32);
                            self.select(id);
                            return true;
                        }
                        Picked::Start => *self.typed.borrow_mut() = Some(typed),
                        Picked::Nothing => {
                            *self.typed.borrow_mut() = None;
                            self.say(format!("No machine is labelled {typed}."));
                        }
                    }
                }
                _ => return false,
            }
            self.sync();
            return true;
        }
        let dir = |c: char| Dir::from_index("hjkl".find(c.to_ascii_lowercase())? as i32);
        let mut chars = text.chars();
        let one = chars.next().filter(|_| chars.next().is_none());
        match (text, one) {
            ("f", _) => {
                *self.typed.borrow_mut() = Some(String::new());
                self.sync();
            }
            ("r", _) => {
                self.turn();
            }
            ("p", _) => self.pin(),
            ("x", _) | (DELETE, _) => self.remove(),
            ("a", _) => self.arrange(),
            ("u", _) => self.undo(),
            ("+", _) => self.ui().set_zoom((self.ui().get_zoom() * 1.25).min(4.0)),
            ("-", _) => self.ui().set_zoom((self.ui().get_zoom() / 1.25).max(1.0)),
            (ESCAPE, _) => self.select(0),
            (_, Some(c)) if let Some(d) = dir(c) => {
                if c.is_ascii_uppercase() {
                    self.nudge(d);
                } else {
                    self.step(d);
                }
            }
            _ => return false,
        }
        true
    }
}

fn wire(app: &Rc<App>, ui: &Planner) {
    let a = Rc::downgrade(app);
    let with = move |f: &dyn Fn(&App)| {
        if let Some(a) = a.upgrade() {
            f(&a);
        }
    };
    let w = with.clone();
    ui.on_add(move |k: MachineKind| {
        w(&|a| {
            a.add(from_ui(k));
        })
    });
    let w = with.clone();
    ui.on_select(move |id| w(&|a| a.select(id as u32)));
    let w = with.clone();
    ui.on_turn(move || {
        w(&|a| {
            a.turn();
        })
    });
    let w = with.clone();
    ui.on_pin(move || w(&|a| a.pin()));
    let w = with.clone();
    ui.on_remove(move || w(&|a| a.remove()));
    let w = with.clone();
    ui.on_arrange(move || w(&|a| a.arrange()));
    let w = with.clone();
    ui.on_undo(move || w(&|a| a.undo()));
    let w = with.clone();
    ui.on_move_to(move |id, c, r| {
        w(&|a| {
            a.move_to(id as u32, c, r);
        })
    });
    let a = Rc::downgrade(app);
    ui.on_can_move(move |id, c, r| a.upgrade().is_some_and(|a| a.can_move(id as u32, c, r)));
    let a = Rc::downgrade(app);
    ui.on_key(move |t| a.upgrade().is_some_and(|a| a.key(&t)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_sits_on_the_footprint() {
        // The U's middle is its gap: the label goes on a covered cell beside it.
        let u = footprint(Machine::Assembly, Turn::R0);
        let (x, y) = label_spot(&u);
        assert!(u.get(x as i32, y as i32), "({x}, {y})");
        let l = footprint(Machine::RobotCell, Turn::R180);
        let (x, y) = label_spot(&l);
        assert!(l.get(x as i32, y as i32), "({x}, {y})");
    }

    #[test]
    fn grid_lines_skip_the_edges() {
        assert_eq!(grid_lines(3, 2, 1), "M 1 0 L 1 2 M 2 0 L 2 2 M 0 1 L 3 1 ");
    }
}
