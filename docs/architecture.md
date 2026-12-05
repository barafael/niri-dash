# Architecture: the dashboard and the tiles

The app provides the tiles; the dashboard arranges them. The line between them is drawn by
`src/tiles/` and `ui/tiles/`, kept by the test `the_dashboard_names_no_kind` in
`src/tiles/mod.rs`, and for the part that has moved out, by the compiler: `crates/board`
(`niri-dash-board`) holds the grid, placement, autolayout and keyboard navigation for any closed
set of tiles, and cannot name niri-dash's. A second app, the floor planner in `crates/planner`,
runs on it with machines whose footprints aren't rectangles. This page shows the whole line as a
split into a dashboard library and the apps on it, what of it is made, and how far the planner
got on what is ([The second app](#the-second-app-a-floor-planner)).

## The split

```mermaid
flowchart LR
    subgraph dash["dashboard library"]
        direction TB
        controls["<b>Dashboard controls</b><br>toggle, show, hide, edit, quit"]
        frame["<b>Theme and frame</b><br>theme.slint, frame.slint"]
        nav["<b>Navigation</b><br>hints, h j k l, enter a tile,<br>expand, key footer"]
        grid["<b>Grid and layout</b><br>placement, collisions,<br>move, resize, pin,<br>shape, undo"]
        auto["<b>Autolayout</b><br>the algorithm, fed sizes,<br>groups and affinities"]
        edit["<b>Edit mode</b><br>picker, settings rows from<br>a schema, caveats shown"]
        shell["<b>Shells</b><br>layer-shell overlay, window,<br>web canvas, a11y"]
        config["<b>Config</b><br>KDL round-trip,<br>comments kept,<br>live reload"]
    end

    subgraph iface["what each app provides"]
        direction TB
        tiles_slint(("@tiles<br>(Slint)"))
        tiles_rs(("Tiles<br>(Rust)"))
    end

    subgraph app["niri-dash (the app)"]
        direction TB
        body["<b>ui/tiles</b><br>kinds.slint: WidgetKind<br>body.slint: WidgetBody"]
        kinds["<b>src/tiles</b><br>Kind, KindInfo, Group,<br>AFFINITIES, caveat, feeds,<br>resident, listed"]
        widgets["<b>ui/widgets, src/app/#lt;widget#gt;.rs</b><br>each tile's body, globals, keys"]
        sections["<b>App sections</b><br>weather config,<br>Inhibit / Dnd controls"]
    end

    subgraph others["other apps (would be)"]
        direction TB
        mon["Monitoring: panels"]
        overview["System overview: hosts, services"]
        restaurant["Restaurant: tables"]
        battleship["Battleship: two boards"]
    end

    subgraph system["niri-dash-system"]
        feeds["<b>Feeds</b><br>audio, wifi, bluetooth, power, …"]
    end

    slint[["<b>slint</b><br>GPL-3.0 OR royalty-free<br>OR commercial"]]

    frame -->|"WidgetBody { inst, round }"| tiles_slint
    nav -->|"the tile takes the keys"| tiles_slint
    grid -->|"info: sizes, shape"| tiles_rs
    auto -->|"groups, affinities"| tiles_rs
    edit -->|"list, settings, caveat"| tiles_rs
    shell -->|"shown: start or stop feeds"| tiles_rs
    config -.->|"app sections pass through"| sections

    tiles_slint -.-|provided by| body
    tiles_rs -.-|provided by| kinds
    iface -.-|provided by| others

    body -->|"one if-line per kind"| widgets
    widgets --> feeds
    kinds -.->|"feeds(kind)"| feeds

    dash --> slint
    app --> slint
```

## The interface

**Rust.** What the dashboard asks of the app's tiles. The part the board needs is the trait
`niri_dash_board::Tile`, which `tiles::Kind` implements: the kinds (`ALL`), their names, their
`KindInfo` (now generic over the kind: its `Group`, settings `Opt` and instance `Settings` are
associated types) and `AFFINITIES`. The rest is still free functions in `src/tiles/`, for the
parts of the dashboard that haven't moved:

| Today | Asks |
|---|---|
| `Kind`, `Kind::name`, `Kind::from_str_opt` | the tile kinds, and their names in the config |
| `Kind::info` → `KindInfo` | title, description, icon, sizes, group, round or not, settings |
| `AFFINITIES` | which kinds sit well together, for autolayout |
| `caveat(caps, kind)` | whether a kind works on this compositor, and why not |
| `listed`, `resident`, `feeds` | which kinds the picker offers; what to run while a kind is shown |
| `kind_to_ui`, `kind_from_ui` | the kind as Slint's `WidgetKind` |
| `App::tile_settings_changed` | a tile's settings changed in edit mode |

**Slint.** Two files under `ui/tiles/`, which the dashboard's `.slint` files import. Slint can't
pass a component as a value, so the tile bodies can't be a runtime registry; they are a file the
app provides. In the split, the dashboard imports `@tiles/body.slint`, and each app points `@tiles`
at its own `ui/tiles` through `slint-build`'s library paths.

- `kinds.slint` exports `enum WidgetKind`, one value per kind.
- `body.slint` exports `WidgetBody`. It takes `inst: WidgetInst` and `round: bool` and reads
  `Nav` to know when the tile has the keys. It is the only place that lists every tile's
  component.

`WidgetInst`, `Nav` and the theme belong to the dashboard; tiles use them, and don't define them.

## What stays where

- **Dashboard, moved:** `crates/board`: `Board` (placement, reflow, refit, pins, snapshots; was
  `layout.rs`), `autolayout`, `nav` (hints and h j k l), `Tile` and `KindInfo`.
- **Dashboard, not yet moved:** `layout.rs` (now the config file around a `Board<Kind>`),
  `app/{edit, nav, arrange, undo, config, look, web, a11y}`, `theme.rs`, `shell.rs`,
  `ui/{app, frame, theme, common}.slint`.
- **App:** `src/tiles/`, `src/app/tiles.rs`, `src/app/<widget>.rs`, `src/cli/say.rs`,
  `ui/tiles/`, `ui/widgets/`, and `crates/system`, which only the app uses.

Still crossing the line, and not caught by the test: `Layout.weather` and
`Control::{Inhibit, Dnd}`. In the split, they become app config sections and app controls.

## The second app: a floor planner

`crates/planner` (`floor-planner`, not published) lays out a factory hall: racks, lathes, a press
with its die cart, a robot cell fenced in an L, an assembly U, conveyors, the hall's pillars. Its
machines are a closed set, an enum that implements `Tile` as niri-dash's widgets do. It is there to
measure the dashboard, not to be a product. Run it with `cargo run -p floor-planner [floor.kdl]`,
or draw it without a window: `--picture out.png --keys "fror"` (each character a key press).

What the board gained for it, all of it niri-dash can ignore:

- **Footprints.** `Footprint::Fixed(&["X..", "XXX"])` is a kind's own shape, one size, as rows of
  cells. Placement, `visible`, `can_place`, `add` and `refit` go by the covered cells (`Cells`,
  `Mask`), so two L's nest where their rectangles overlap. Pushing others aside still goes by
  rectangles, which is safe and only less dense.
- **Turns.** `Placed::turn` and `Board::turn` turn a fixed footprint by quarters, about its middle.
- **A board that doesn't push.** `Board::pushes = false`: a move only goes where there is room.
- **Autolayout keeps a footprint whole.** Guillotine and Treemap give each tile a region; a fixed
  footprint takes its own size in the middle of it, as a round widget takes a square, and every
  algorithm keeps its size and turn. (Found by the planner's test: a conveyor turned upright came
  back lying down.)

### How far the dashboard went

| Part | For the planner | |
|---|---|---|
| `Board`: add, move, pin, refit, undo | used as it is | after footprints, turns and `pushes` |
| `autolayout` (Neighbours by material flow) | used as it is | after the footprint fix above |
| `nav`: hints, `pick`, `neighbor`, `start` | used as it is | `pick` now says `Picked`, not `Result<_, ()>` |
| `Tile`, `KindInfo`, `check_kinds` | used as it is | the planner's table is checked like niri-dash's |
| `ui/theme.slint`, `ui/controls/buttons.slint` | imported through a `@dash` library path | drags all of `data.slint` along (below) |
| `ui/frame.slint`, `ui/app.slint`: the frame, edit mode, the grid | rewritten (`ui/planner.slint`, ~300 lines) | see below |
| `src/app/{edit, nav, arrange, undo}`: the glue | rewritten (`src/app.rs`, ~470 lines) | see below |
| `shell.rs`, `app/wayland.rs`: where it shows | replaced by winit | |
| the store (`niri-dash-system`): config.kdl | replaced by `src/floor.rs` (~100 lines) | |

What didn't generalize, and what it would take:

- **The Rust glue is methods on niri-dash's `App`, over Slint types niri-dash's build generates.**
  `Dash`, `WidgetInst` and `Nav` exist once per crate that compiles the `.slint` files, so a
  library can't name them. Dragging, the drop ghost, selecting, moving with the keys, undo and the
  hint labels were written again for the planner. To share them, the glue would work on the board
  and plain data and leave the property calls to the app, or the app would implement a trait for
  its generated component (a macro in the library could write it).
- **The frame and edit mode are rectangles.** The resize handles, the drop ghost, the card's
  rounded clip and the grid's background (one `Rectangle` per cell) assume rectangular tiles on a
  screen-sized grid. The planner draws each footprint's outline as a `Path` (`Mask::outline`), the
  grid as two paths of lines, and zooms.
- **`data.slint` mixes the dashboard's structs with every widget's globals**, and `theme.slint`
  imports `WeatherIcon` from it: importing the theme compiles all of niri-dash's widget data into
  the planner. `WidgetInst` carries niri-dash's `WidgetOpts`. Splitting `data.slint` into the
  dashboard's part and the app's is the next mechanical step.
- **Where it shows and where it is kept are niri-dash's.** The Wayland platform is tied to `App`;
  the store knows niri-dash's widget nodes (nothing that turns) and paths.
- **What autolayout doesn't know about floors.** It never turns a machine, measures neighbours by
  their rectangles rather than where material goes in and out, and takes affinities per kind,
  where a floor's flow is per machine (this lathe feeds that mill).

Two build notes. The planner turns on Slint's winit backend; under `cargo build --workspace`
feature unification compiles it into niri-dash too, unused (niri-dash installs its own platform).
And publishing niri-dash now needs `niri-dash-board` on crates.io first.

## Licensing

The library, like the app and `niri-dash-system`, is MIT OR Apache-2.0. It depends on `slint`
without bundling it. Each app is the Application that Slint's license speaks of, so it is the app
that picks GPL-3.0, royalty-free or commercial, and meets it: for royalty-free, the "Made with
Slint" badge on a public page or `AboutSlint` in an About screen. Two choices would take an app
outside the royalty-free license:

- loading tiles at runtime (`slint-interpreter`, plugins), which exposes Slint's APIs;
- shipping on an embedded system, such as a kiosk or a machine panel.
