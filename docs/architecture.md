# Architecture: the dashboard and the tiles

The app provides the tiles; the dashboard arranges them. Today both live in this crate, with the
line between them drawn by `src/tiles/` and `ui/tiles/` and kept by the test
`the_dashboard_names_no_kind` in `src/tiles/mod.rs`. This page shows that line as a split into a
dashboard library and an app built on it. The split is not made yet: it is worth doing once a
second app exists, and it is mechanical because the line already holds.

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

**Rust.** What the dashboard asks of the app's tiles, today the free functions in `src/tiles/`, in
the split a trait:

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

- **Dashboard:** `layout.rs` (minus `Kind`), `autolayout/`, `nav.rs`, `app/{edit, nav, arrange,
  undo, config, look, web, a11y}`, `theme.rs`, `shell.rs`, `ui/{app, frame, theme, common}.slint`.
- **App:** `src/tiles/`, `src/app/tiles.rs`, `src/app/<widget>.rs`, `src/cli/say.rs`,
  `ui/tiles/`, `ui/widgets/`, and `crates/system`, which only the app uses.

Still crossing the line, and not caught by the test: `Layout.weather` and
`Control::{Inhibit, Dnd}`. In the split, they become app config sections and app controls.

## Licensing

The library, like the app and `niri-dash-system`, is MIT OR Apache-2.0. It depends on `slint`
without bundling it. Each app is the Application that Slint's license speaks of, so it is the app
that picks GPL-3.0, royalty-free or commercial, and meets it: for royalty-free, the "Made with
Slint" badge on a public page or `AboutSlint` in an About screen. Two choices would take an app
outside the royalty-free license:

- loading tiles at runtime (`slint-interpreter`, plugins), which exposes Slint's APIs;
- shipping on an embedded system, such as a kiosk or a machine panel.
