//! The planner driven as a user would, through its UI's callbacks, on a headless window. Slint
//! wants one thread and one platform per process, so this is one plain program.

use floor_planner::{MachineKind, Planner, app::App, floor, headless};
use niri_dash_board::{Tile, Turn};
use slint::{ComponentHandle, Model};

fn main() {
    let window = headless::install(1200, 800).expect("a headless platform");
    let ui = Planner::new().expect("the planner's UI");
    ui.show().expect("shown");
    let dir = std::env::temp_dir().join(format!("floor-planner-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary directory");
    let file = dir.join("floor.kdl");
    let app = App::new(&ui, floor::empty(12, 8), Some(file.clone()));

    // Added from the palette: the first free spot, selected.
    ui.invoke_add(MachineKind::RobotCell);
    let robot = app.selected();
    assert_ne!(robot, 0, "the robot cell is selected");
    assert_eq!(app.board().get(robot).unwrap().rect().col, 0);
    ui.invoke_add(MachineKind::Conveyor);
    let belt = app.selected();
    assert_ne!(belt, robot);

    // The belt goes into the L's empty corner, which its rectangle overlaps.
    // XXXX
    // XXXX
    // XX..   the robot cell at (0, 0); its free corner is (2..4, 2..4).
    // XX..
    assert!(
        !ui.invoke_can_move(belt as i32, 1, 0),
        "onto the robot cell"
    );
    assert!(
        !ui.invoke_can_move(belt as i32, 1, 2),
        "six long, over the L's foot"
    );
    ui.invoke_select(belt as i32);
    assert!(app.key("r"), "turned upright");
    assert_eq!(app.board().get(belt).unwrap().turn, Turn::R90);
    let (w, h) = (
        app.board().get(belt).unwrap().w,
        app.board().get(belt).unwrap().h,
    );
    assert_eq!((w, h), (1, 6));
    assert!(
        ui.invoke_can_move(belt as i32, 3, 2),
        "up the L's open side"
    );
    ui.invoke_move_to(belt as i32, 3, 2);
    let r = app.board().get(belt).unwrap().rect();
    assert_eq!((r.col, r.row), (3, 2));
    assert!(r.overlaps(&app.board().get(robot).unwrap().rect()));
    assert_eq!(ui.get_machines().row_count(), 2, "both show");

    // Nothing pushes: moving the robot cell onto the belt is refused, and nothing moves.
    ui.invoke_select(robot as i32);
    assert!(
        ui.invoke_can_move(robot as i32, 1, 0),
        "one right, its foot still clears the belt"
    );
    assert!(!ui.invoke_can_move(robot as i32, 2, 0));
    ui.invoke_move_to(robot as i32, 2, 0);
    assert_eq!(app.board().get(robot).unwrap().col, 0);
    assert_eq!(app.board().get(belt).unwrap().rect(), r);

    // Pinned, it stays put.
    assert!(app.key("p"));
    assert!(app.board().get(robot).unwrap().pinned);
    assert!(!ui.invoke_can_move(robot as i32, 6, 0));
    assert!(app.key("p"));

    // Labels: f, then a machine's two letters, select it.
    ui.invoke_select(0);
    assert!(app.key("f"));
    assert!(ui.get_hinting());
    let co = Tile::info(floor_planner::machines::Machine::Conveyor).hint;
    for c in co.chars() {
        assert!(app.key(&c.to_string()));
    }
    assert!(!ui.get_hinting());
    assert_eq!(app.selected(), belt);

    // h j k l walk between machines; H J K L move the selected one.
    assert!(app.key("h"));
    assert_eq!(app.selected(), robot, "the robot cell is left of the belt");
    assert!(app.key("L"));
    assert_eq!(app.board().get(robot).unwrap().col, 1);
    assert!(app.key("L"));
    assert_eq!(
        app.board().get(robot).unwrap().col,
        1,
        "the belt is in the way"
    );
    assert!(app.key("J"));
    assert_eq!(
        app.board().get(robot).unwrap().row,
        0,
        "a row down, its top arm reaches the belt"
    );
    assert!(app.key("H"));
    assert_eq!(app.board().get(robot).unwrap().col, 0);

    // Undo goes back a step at a time, and the file follows.
    assert!(app.key("u"));
    assert_eq!(app.board().get(robot).unwrap().col, 1);
    let saved = floor::read(&file).expect("the floor was saved");
    assert_eq!(saved.get(robot).unwrap().col, 1);
    assert_eq!(saved.get(belt).unwrap().turn, Turn::R90);

    // Removed, and back with u.
    ui.invoke_select(belt as i32);
    assert!(app.key("x"));
    assert!(app.board().get(belt).is_none());
    assert!(app.key("u"));
    assert!(app.board().get(belt).is_some());

    // Arranged by material flow: every machine still whole and apart.
    for k in [MachineKind::Lathe, MachineKind::Mill, MachineKind::Rack] {
        ui.invoke_add(k);
    }
    ui.invoke_arrange();
    let b = app.board();
    assert_eq!(b.visible().len(), b.widgets.len(), "{:?}", ui.get_status());
    for p in &b.widgets {
        assert_eq!(p.turn.size(p.kind.info().default_size), (p.w, p.h), "{p:?}");
    }
    drop(b);

    headless::picture(&window, &dir.join("floor.png")).expect("a picture");
    std::fs::remove_dir_all(&dir).ok();
    println!("floor: ok");
}
