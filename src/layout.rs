//! The dashboard's layout, declared in `~/.config/niri-dash/config.kdl`: the widgets on the grid
//! (a [`Board`] of niri-dash's [`Kind`]s), the theme, the grid's size and the rest of the file.
//!
//! The file is the source of truth. Edit mode writes changes back into it in place, so comments
//! and formatting the user wrote survive; widgets the user edits by hand are picked up live.

use crate::tiles::Kind;
use kdl::KdlValue;
use niri_dash_board::{Board, Turn, nav::check_hints};
pub use niri_dash_board::{Placed, ROUND_SIZE, Rect, Refit, Shape, Snapshot};
pub use niri_dash_system::store::doc::{COLUMNS, ROWS};
use niri_dash_system::store::{
    self, CONFIG_VERSION, Config, ConfigFile, Op, Paths, Rev, SyntaxError, Widget, WidgetId,
    doc::{child_values, float, grid_of, int, parse_doc, theme_of, version_of},
};
use std::{path::PathBuf, str::FromStr};
use strum::{AsRefStr, EnumString, IntoEnumIterator};

/// The rectangle as config.kdl's store has it.
fn stored_rect(r: Rect) -> store::Rect {
    store::Rect {
        col: r.col,
        row: r.row,
        w: r.w,
        h: r.h,
    }
}

/// The shape as config.kdl's store has it.
fn stored_shape(s: Shape) -> store::Shape {
    match s {
        Shape::Rect => store::Shape::Rect,
        Shape::Round => store::Shape::Round,
    }
}

/// A widget, as config.kdl has it.
fn written(p: &Placed<Kind>) -> Widget {
    Widget {
        name: p.kind.name().to_string(),
        at: stored_rect(p.rect()),
        shape: stored_shape(p.shape),
        default_shape: stored_shape(p.kind.info().initial_shape()),
        pinned: p.pinned,
        settings: p.settings.clone(),
    }
}

pub use niri_dash_system::weather::WeatherConfig;

/// How the dashboard is drawn. `Auto` uses the GPU when EGL works and falls back to software.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, EnumString, AsRefStr)]
#[strum(serialize_all = "kebab-case", ascii_case_insensitive)]
pub enum RendererChoice {
    #[default]
    Auto,
    Gpu,
    Software,
}

/// What config.kdl was last told: the changes since are what [`Layout::changes`] makes of it.
#[derive(Debug, Clone)]
struct Told {
    widgets: Vec<Placed<Kind>>,
    colorscheme: String,
    style: String,
    style_overrides: Vec<(String, KdlValue)>,
    grid: Option<(i32, i32)>,

    /// The file was just read: write every widget into it as the layout has it, which also tidies
    /// what was written another way (a round widget given `width=`, a size too small).
    whole: bool,
}

#[derive(Debug, Clone)]
pub struct Layout {
    /// The widgets, and the grid in use: the explicit one, or what fits the screen.
    pub board: Board<Kind>,
    /// The theme: a color scheme and a style, each a name (a file in colorschemes/ or styles/)
    /// or a path.
    pub colorscheme: String,
    pub style: String,
    /// Per-variable adjustments on top of the style, from the theme node's children:
    /// `theme colorscheme="…" style="…" { radius 12 }`.
    pub style_overrides: Vec<(String, KdlValue)>,
    pub weather: WeatherConfig,
    /// The settings the layout algorithms start with: the `autolayout` line, if there is one.
    pub autolayout: crate::autolayout::Params,
    /// Takes effect on restart.
    pub renderer: RendererChoice,
    /// The `grid columns=… rows=…` the file sets, if any; without it the screen decides
    /// ([`Layout::set_screen_grid`]).
    pub grid: Option<(i32, i32)>,
    /// The version of config.kdl the layout is from: what changes to it are made on.
    rev: Rev,

    told: Told,

    /// The file, to see what saving writes: the store has the real one.
    #[cfg(test)]
    file: ConfigFile,
}

const HEADER: &str = r#"// niri-dash layout.
//
// The dashboard is a grid of square cells. `grid columns=16 rows=9` sets how many; the cells get
// as big as fits the screen. Without a `grid` line there are as many 100 px cells as fit. Every
// widget sits at a column and row (counting from 0) and spans `width` x `height` cells. Round
// widgets are square: give them `size=N` and `shape="round"`. `pinned=#true` keeps a widget where
// it is: nothing pushes it aside, and Arrange lays the others out around it. `hint="x"` gives a
// widget its own label for `f` (otherwise it is its kind's two letters). Widgets that don't fit
// a smaller screen, or overlap one listed earlier, are hidden rather than moved. Changing the grid
// moves the widgets that no longer fit. Edit mode won't make it too small for them; a grid set too
// small here removes the ones there is no room for.
//
// Edit mode (the pencil, or right-click the background) writes changes back into this file and
// keeps your comments. Changes you save here show up right away.
//
"#;

/// The header's list of widget names, wrapped like the rest of it.
fn widget_list() -> String {
    const WIDTH: usize = 99;
    let mut out = String::new();
    let mut line = String::from("// Widgets:");
    for name in Kind::iter().map(Kind::name) {
        if line.len() + 1 + name.len() > WIDTH {
            out.push_str(&line);
            out.push('\n');
            line = String::from("//         ");
        }
        line.push(' ');
        line.push_str(name);
    }
    out.push_str(&line);
    out.push('\n');
    out
}

const DEFAULT: &str = include_str!("../assets/config.kdl");

/// The layout to start from: a browser's window can be a phone's, so it goes by the page's shape.
fn default_layout() -> &'static str {
    #[cfg(target_arch = "wasm32")]
    if crate::web::is_portrait() {
        return include_str!("../assets/config-portrait.kdl");
    }
    DEFAULT
}

impl Layout {
    /// Where config.kdl is. Color schemes and styles live in the same directory.
    pub fn path() -> PathBuf {
        Paths::from_env().config
    }

    pub fn default_text() -> String {
        format!("{HEADER}{}\n{}", widget_list(), default_layout())
    }

    /// Parse a config. Unknown widgets and bad values are skipped with a warning.
    pub fn parse(text: &str) -> Result<(Self, Vec<String>), SyntaxError> {
        Ok(Self::from_config(&Config {
            rev: Rev::default(),
            file: ConfigFile::open(parse_doc(text)?),
        }))
    }

    /// The layout config.kdl describes as the store read it, or, where it doesn't parse, the
    /// default one, with a warning saying why (changes to it aren't saved).
    pub fn from_saved(config: &Result<Config, SyntaxError>) -> (Self, Vec<String>) {
        match config {
            Ok(config) => Self::from_config(config),
            Err(e) => {
                let (l, _) = Self::parse(&Self::default_text()).expect("the default parses");
                (l, vec![format!("config.kdl: {e}")])
            }
        }
    }

    /// The layout `config` describes, its widgets with the file's ids. Unknown widgets and bad
    /// values are skipped with a warning.
    pub fn from_config(config: &Config) -> (Self, Vec<String>) {
        let file = &config.file;
        let doc = file.doc();
        let mut warnings = Vec::new();
        match version_of(doc) {
            Ok(version) if version > CONFIG_VERSION => warnings.push(format!(
                "config.kdl is version {version}, from a newer niri-dash (this one knows \
                 {CONFIG_VERSION}): it's read as well as it can be, and edits aren't saved"
            )),
            Ok(_) => {}
            Err(e) => warnings.push(e),
        }
        let grid = grid_of(doc, &mut warnings);
        if doc.get("cell-size").is_some() {
            warnings.push(
                "cell-size is no longer read: set the number of cells with \
                 `grid columns=… rows=…` instead"
                    .into(),
            );
        }
        let theme = theme_of(doc, &mut warnings);
        let mut weather = WeatherConfig::default();
        if let Some(node) = doc.get("weather") {
            weather.location = node
                .get("location")
                .and_then(|v| v.as_string())
                .map(str::to_string);
            let num = |k: &str| node.get(k).and_then(float);
            weather.coords = num("latitude").zip(num("longitude"));
            weather.fahrenheit =
                node.get("units").and_then(|v| v.as_string()) == Some("fahrenheit");
        }
        let autolayout = doc.get("autolayout").map_or_else(Default::default, |n| {
            crate::autolayout::Params::from_node(n, &mut warnings)
        });
        let renderer = match doc.get_arg("renderer").map(|v| v.as_string()) {
            None => RendererChoice::Auto,
            Some(Some(r)) if let Ok(r) = r.parse() => r,
            Some(_) => {
                warnings.push(r#"renderer must be "auto", "gpu" or "software""#.into());
                RendererChoice::Auto
            }
        };
        let mut widgets = Vec::new();
        if let Some(children) = doc.get("layout").and_then(|n| n.children()) {
            for (&WidgetId(id), node) in file.ids().iter().zip(children.nodes()) {
                let name = node.name().value();
                let Some(kind) = Kind::from_str_opt(name) else {
                    warnings.push(format!("unknown widget `{name}`"));
                    continue;
                };
                let shape = match node
                    .get("shape")
                    .and_then(|v| v.as_string())
                    .map(Shape::from_str)
                {
                    None => kind.info().initial_shape(),
                    Some(Ok(Shape::Round)) if !kind.info().can_be_round => {
                        warnings.push(format!("{name} can't be round"));
                        Shape::Rect
                    }
                    Some(Ok(shape)) => shape,
                    Some(Err(_)) => {
                        warnings.push(format!("{name}: unknown shape (use \"rect\" or \"round\")"));
                        Shape::Rect
                    }
                };
                let (dw, dh) = kind.info().default_size;
                // A size or a place that isn't a whole number is said, and left out.
                let mut prop = |key| {
                    int(node, key).unwrap_or_else(|e| {
                        warnings.push(format!("{name}: {e}"));
                        None
                    })
                };
                let size = prop("size");
                let w = prop("width")
                    .or(size)
                    .unwrap_or(if shape == Shape::Round {
                        ROUND_SIZE
                    } else {
                        dw
                    })
                    .max(1);
                let h = prop("height")
                    .or(size)
                    .unwrap_or(if shape == Shape::Round {
                        ROUND_SIZE
                    } else {
                        dh
                    })
                    .max(1);
                let (col, row) = (prop("col"), prop("row"));
                let (w, h) = shape.fit(w, h);
                let (Some(col), Some(row)) = (col, row) else {
                    warnings.push(format!("{name}: needs col= and row="));
                    continue;
                };
                let (settings, bad) = child_values(node);
                warnings.extend(
                    bad.into_iter()
                        .map(|k| format!("{name} {{ {k} }}: expected a value")),
                );
                warnings.extend(crate::widget_settings::check(kind, &settings));
                widgets.push(Placed {
                    id,
                    kind,
                    shape,
                    turn: Turn::R0,
                    col,
                    row,
                    w,
                    h,
                    pinned: node
                        .get("pinned")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    settings,
                    hint: node
                        .get("hint")
                        .and_then(|v| v.as_string())
                        .map(str::to_string),
                });
            }
        } else {
            warnings.push("no `layout { … }` block".into());
        }
        check_hints(&mut widgets, &mut warnings);
        let told = Told {
            widgets: widgets.clone(),
            colorscheme: theme.colorscheme.clone(),
            style: theme.style.clone(),
            style_overrides: theme.overrides.clone(),
            grid,
            whole: true,
        };
        let layout = Layout {
            board: Board {
                widgets,
                cols: grid.map_or(16, |g| g.0),
                rows: grid.map_or(9, |g| g.1),
                pushes: true,
                next_id: file.next_id(),
            },
            colorscheme: theme.colorscheme,
            style: theme.style,
            style_overrides: theme.overrides,
            weather,
            autolayout,
            renderer,
            grid,
            rev: config.rev,
            told,
            #[cfg(test)]
            file: file.clone(),
        };
        let hidden: Vec<String> = layout
            .board
            .widgets
            .iter()
            .filter(|w| w.col < 0 || w.row < 0)
            .map(|w| format!("{}: negative position", w.kind.name()))
            .collect();
        warnings.extend(hidden);
        (layout, warnings)
    }

    /// config.kdl as it is now, read without a store (and a missing one not written): the
    /// default layout where there is none, or it doesn't parse.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read() -> Self {
        let text = std::fs::read_to_string(Self::path()).unwrap_or_else(|_| Self::default_text());
        Self::parse(&text)
            .or_else(|_| Self::parse(&Self::default_text()))
            .expect("the default parses")
            .0
    }

    /// What changed since config.kdl was last told ([`Layout::told`]), as ops on the file:
    /// widgets gone and come (each before the next one that was there already, so one that
    /// comes back takes its old place), and what changed of those that stayed.
    pub fn changes(&self) -> Vec<Op> {
        let told = &self.told;
        let whole = told.whole;
        let mut ops = Vec::new();
        if whole || (&told.colorscheme, &told.style) != (&self.colorscheme, &self.style) {
            ops.push(Op::Theme {
                colorscheme: self.colorscheme.clone(),
                style: self.style.clone(),
            });
        }
        if whole || told.style_overrides != self.style_overrides {
            ops.push(Op::StyleOverrides(self.style_overrides.clone()));
        }
        if whole || told.grid != self.grid {
            ops.push(Op::Grid(self.grid));
        }
        let was = |id: u32| told.widgets.iter().find(|w| w.id == id);
        for w in &told.widgets {
            if self.board.get(w.id).is_none() {
                ops.push(Op::Remove(WidgetId(w.id)));
            }
        }
        for (i, w) in self.board.widgets.iter().enumerate() {
            let id = WidgetId(w.id);
            let Some(old) = was(w.id) else {
                let before = self.board.widgets[i + 1..]
                    .iter()
                    .find(|n| was(n.id).is_some())
                    .map(|n| WidgetId(n.id));
                ops.push(Op::Add {
                    id,
                    before,
                    widget: written(w),
                });
                continue;
            };
            if whole || old.settings != w.settings {
                ops.push(Op::Settings {
                    id,
                    values: w.settings.clone(),
                });
            }
            // Before the place: a `pinned` added goes where it always went, ahead of the size.
            if whole || old.pinned != w.pinned {
                ops.push(Op::Pin {
                    id,
                    pinned: w.pinned,
                });
            }
            if whole || (old.rect(), old.shape) != (w.rect(), w.shape) {
                ops.push(Op::Place {
                    id,
                    at: stored_rect(w.rect()),
                    shape: stored_shape(w.shape),
                    default_shape: stored_shape(w.kind.info().initial_shape()),
                });
            }
        }
        ops
    }

    /// What to tell the store about what changed ([`Layout::changes`]), if anything did: call
    /// [`Layout::mark_told`] once it is on its way.
    pub fn tell(&self) -> Option<store::Command> {
        let ops = self.changes();
        (!ops.is_empty()).then_some(store::Command::Config { rev: self.rev, ops })
    }

    /// The file has been told everything there is: there are no [`Layout::changes`] now.
    pub fn mark_told(&mut self) {
        self.told = Told {
            widgets: self.board.widgets.clone(),
            colorscheme: self.colorscheme.clone(),
            style: self.style.clone(),
            style_overrides: self.style_overrides.clone(),
            grid: self.grid,
            whole: false,
        };
    }

    /// The config text for the current layout: the file as it was read, with what changed since
    /// made in it ([`Layout::changes`]), as the store makes them. Everything else is kept as
    /// written.
    #[cfg(test)]
    pub fn render(&mut self) -> String {
        self.file.apply(self.changes());
        self.mark_told();
        self.file.text()
    }

    /// The layout from config.kdl as someone else changed it (the store kept the ids of widgets
    /// still there, so the UI doesn't rebuild them), and the warnings about it. If the file sets
    /// a different grid, the widgets are fitted into it ([`Layout::refit`]).
    pub fn reload(&mut self, config: &Config) -> (Refit<Kind>, Vec<String>) {
        let (mut other, warnings) = Layout::from_config(config);
        other.board.next_id = other.board.next_id.max(self.board.next_id);
        let regrid = other.grid.is_some() && other.grid != self.grid;
        if other.grid.is_none() {
            (other.board.cols, other.board.rows) = (self.board.cols, self.board.rows);
        }
        *self = other;
        let refit = if regrid {
            self.board.refit()
        } else {
            Refit::default()
        };
        (refit, warnings)
    }

    /// Put the default widgets back. On an explicit grid they are fitted into it.
    pub fn reset(&mut self) -> Refit<Kind> {
        let (fresh, _) = Self::parse(&Self::default_text()).expect("default config parses");
        // Keep the user's file around it (comments, the grid); only the widgets are reset.
        let board = &mut self.board;
        board.widgets.clear();
        for mut w in fresh.board.widgets {
            w.id = board.next_id;
            board.next_id += 1;
            board.widgets.push(w);
        }
        if self.grid.is_some() {
            self.board.refit()
        } else {
            Refit::default()
        }
    }

    /// Set the grid size that fits the current screen, for the automatic grid (an explicit one
    /// stays). This never moves widgets: ones that don't fit are hidden here and come back on a
    /// larger screen, so a transient size can't damage the saved layout.
    pub fn set_screen_grid(&mut self, cols: i32, rows: i32) {
        if self.grid.is_none() {
            self.board.cols = cols.max(1);
            self.board.rows = rows.max(1);
        }
    }

    /// Use a grid of `cols` x `rows` (clamped to [`COLUMNS`] and [`ROWS`]), or go back to the
    /// automatic one with `None`. An explicit grid is fitted into ([`Layout::refit`]); the
    /// automatic one only hides what doesn't fit, as [`Layout::set_screen_grid`] does.
    pub fn set_grid(&mut self, grid: Option<(i32, i32)>) -> Refit<Kind> {
        let grid = grid.map(|(c, r)| {
            (
                c.clamp(*COLUMNS.start(), *COLUMNS.end()),
                r.clamp(*ROWS.start(), *ROWS.end()),
            )
        });
        self.grid = grid;
        match grid {
            Some((c, r)) => {
                (self.board.cols, self.board.rows) = (c, r);
                self.board.refit()
            }
            None => Refit::default(),
        }
    }

    /// The widget a standalone app shows: the first of that kind in the file (for its shape and
    /// settings), or a default one.
    pub fn solo_widget(&self, kind: Kind) -> Placed<Kind> {
        self.board
            .widgets
            .iter()
            .find(|p| p.kind == kind)
            .cloned()
            .unwrap_or_else(|| Placed::new(0, kind, 0, 0))
    }

    pub fn settings_mut(&mut self, id: u32) -> Option<&mut Vec<(String, KdlValue)>> {
        self.board.get_mut(id).map(|w| &mut w.settings)
    }
}

/// The cell size of the automatic grid (no `grid` node), in logical pixels. The UI has its own
/// copy (`auto-cell` in app.slint).
pub const AUTO_CELL: f32 = 100.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Layout {
        let (mut l, warnings) = Layout::parse(&Layout::default_text()).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        l.set_screen_grid(16, 9);
        l
    }

    fn id_of(l: &Layout, kind: Kind) -> u32 {
        l.board.widgets.iter().find(|w| w.kind == kind).unwrap().id
    }

    #[test]
    fn pinned_widgets_are_not_pushed_aside() {
        let mut l = grid();
        let windows = id_of(&l, Kind::Windows);
        l.board.toggle_pin(windows);
        let wall = l.board.get(windows).unwrap().rect();
        // Dropping something onto it is refused outright.
        let clock = id_of(&l, Kind::Clock);
        assert!(!l.board.move_reflow(clock, wall.col, wall.row, (0, 1)));
        // Everything else can be moved about as before, and never touches the wall.
        let mut rng = 0x9E3779B9u32;
        let mut next = |n: i32| {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            ((rng >> 8) as i32).rem_euclid(n)
        };
        let ids: Vec<u32> = l
            .board
            .widgets
            .iter()
            .map(|w| w.id)
            .filter(|&i| i != windows)
            .collect();
        let mut moved = 0;
        for _ in 0..400 {
            let id = ids[next(ids.len() as i32) as usize];
            let r = l.board.get(id).unwrap().rect();
            let ok = if next(2) == 0 {
                l.board.move_reflow(id, next(16), next(9), (0, 1))
            } else {
                l.board.resize_reflow(
                    id,
                    Rect {
                        w: r.w + next(3) - 1,
                        h: r.h + next(3) - 1,
                        ..r
                    },
                )
            };
            moved += ok as i32;
            assert_eq!(
                l.board.get(windows).unwrap().rect(),
                wall,
                "the pinned widget moved"
            );
            assert_eq!(
                l.board.visible().len(),
                l.board.widgets.len(),
                "a widget overlaps or fell off"
            );
        }
        assert!(
            moved > 50,
            "only {moved} of 400 edits worked around the pin"
        );
    }

    #[test]
    fn a_pinned_widget_cannot_be_moved_resized_or_reshaped_until_unpinned() {
        let mut l = grid();
        let vol = id_of(&l, Kind::Volume);
        let was = l.board.get(vol).unwrap().rect();
        assert_eq!(l.board.toggle_pin(vol), Some(true));
        assert!(!l.board.move_reflow(vol, was.col, was.row + 1, (0, 1)));
        assert!(!l.board.resize_reflow(
            vol,
            Rect {
                w: was.w + 1,
                h: was.h + 1,
                ..was
            }
        ));
        assert!(!l.board.toggle_shape(vol));
        assert_eq!(l.board.get(vol).unwrap().rect(), was);
        assert_eq!(l.board.toggle_pin(vol), Some(false));
        assert!(l.board.toggle_shape(vol), "unpinned, it reshapes again");
    }

    #[test]
    fn new_widgets_go_around_pinned_ones() {
        let mut l = grid();
        for w in l.board.widgets.clone() {
            l.board.toggle_pin(w.id);
        }
        let before: Vec<Rect> = l.board.widgets.iter().map(Placed::rect).collect();
        // Everything is pinned: adding finds free cells or nothing, and never moves a pin.
        let _ = l.board.add(Kind::Clock);
        let _ = l.board.add_at(Kind::Calendar, Turn::R0, 0, 0);
        let after: Vec<Rect> = l
            .board
            .widgets
            .iter()
            .take(before.len())
            .map(Placed::rect)
            .collect();
        assert_eq!(before, after);
        assert_eq!(l.board.visible().len(), l.board.widgets.len());
    }

    #[test]
    fn pinned_is_kept_in_config_kdl() {
        let mut l = grid();
        let clock = id_of(&l, Kind::Clock);
        l.board.toggle_pin(clock);
        let out = l.render();
        // (The comments at the top of the file mention it too: look at the widgets.)
        let body = &out[out.find("\nlayout {").expect("a layout block")..];
        assert_eq!(body.matches("pinned=#true").count(), 1, "{out}");
        let (mut back, warnings) = Layout::parse(&out).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            back.board
                .widgets
                .iter()
                .filter(|w| w.pinned)
                .map(|w| w.kind)
                .collect::<Vec<_>>(),
            [Kind::Clock]
        );
        back.board.toggle_pin(id_of(&back, Kind::Clock));
        let text = back.render();
        assert!(!text[text.find("\nlayout {").unwrap()..].contains("pinned="));
    }

    #[test]
    fn default_layout_has_no_overlaps() {
        let l = grid();
        assert_eq!(l.board.visible().len(), l.board.widgets.len());
        for a in l.board.visible() {
            assert!(
                l.board.can_place(a.id, a.col, a.row, a.w, a.h),
                "{a:?} overlaps"
            );
        }
    }

    #[test]
    fn can_place_rejects_overlap_and_accepts_free() {
        let mut l = grid();
        let clock = id_of(&l, Kind::Clock);
        assert!(!l.board.can_place(clock, 4, 0, 4, 2), "onto windows widget");
        l.board.remove(id_of(&l, Kind::Windows));
        assert!(l.board.can_place(clock, 4, 0, 4, 2));
        let before = l.board.widgets.iter().map(Placed::rect).collect::<Vec<_>>();
        assert!(l.board.move_reflow(clock, 4, 0, (0, 1)));
        let moved: Vec<_> = l
            .board
            .widgets
            .iter()
            .filter(|w| w.id != clock)
            .map(Placed::rect)
            .filter(|r| !before.contains(r))
            .collect();
        assert!(moved.is_empty(), "nothing else moves: {moved:?}");
    }

    #[test]
    fn round_is_square() {
        let mut l = grid();
        let clock = id_of(&l, Kind::Clock);
        l.board.remove(id_of(&l, Kind::Windows));
        assert!(l.board.toggle_shape(clock));
        let p = l.board.get(clock).unwrap();
        assert_eq!((p.shape, p.w, p.h), (Shape::Round, 2, 2));
        assert_eq!(l.board.clamp_size(p, 3, 2), (3, 3));
        assert_eq!(
            l.board.clamp_size(p, 0, 0),
            (1, 1),
            "round ones go down to a cell"
        );
        assert!(
            !l.board.can_place(clock, p.col, p.row, 3, 3),
            "3x3 would overlap the weather widget"
        );
        l.board.remove(id_of(&l, Kind::Weather));
        let target = Rect {
            w: 3,
            h: 2,
            ..l.board.get(clock).unwrap().rect()
        };
        assert!(l.board.resize_reflow(clock, target));
        let p = l.board.get(clock).unwrap();
        assert_eq!((p.w, p.h), (3, 3));
    }

    #[test]
    fn resizing_from_the_left_and_top_keeps_the_far_sides() {
        let mut l = Layout::parse(
            "grid columns=16 rows=9\nlayout {\n    clock col=4 row=3 width=4 height=3\n}\n",
        )
        .unwrap()
        .0;
        l.set_screen_grid(16, 9);
        let clock = id_of(&l, Kind::Clock);
        let (min_w, min_h) = l.board.get(clock).unwrap().min_size();
        // Out to the top left: the bottom right corner stays.
        let out = Rect {
            col: 2,
            row: 1,
            w: 6,
            h: 5,
        };
        assert!(l.board.resize_reflow(clock, out));
        assert_eq!(l.board.get(clock).unwrap().rect(), out);
        // Far below its minimum: it stops there, the bottom right corner still in place.
        let tiny = Rect {
            col: 7,
            row: 5,
            w: 1,
            h: 1,
        };
        assert!(l.board.resize_reflow(clock, tiny));
        let r = l.board.get(clock).unwrap().rect();
        assert_eq!((r.w, r.h), (min_w, min_h));
        assert_eq!((r.col + r.w, r.row + r.h), (8, 6));
        // Past the grid's edge: refused.
        let past = Rect { col: -1, ..r };
        assert!(!l.board.resize_reflow(clock, past));
    }

    #[test]
    fn smaller_grid_hides_without_moving() {
        let mut l = grid();
        let before: Vec<_> = l
            .board
            .widgets
            .iter()
            .map(|w| (w.id, w.col, w.row, w.w, w.h))
            .collect();
        l.set_screen_grid(4, 3);
        assert!(l.board.hidden_count() > 0);
        l.set_screen_grid(16, 9);
        let after: Vec<_> = l
            .board
            .widgets
            .iter()
            .map(|w| (w.id, w.col, w.row, w.w, w.h))
            .collect();
        assert_eq!(before, after);
        assert_eq!(l.board.hidden_count(), 0);
    }

    #[test]
    fn overlapping_widget_from_file_is_hidden() {
        let (mut l, _) = Layout::parse("layout {\n clock col=0 row=0 width=4 height=2\n calendar col=1 row=1 width=4 height=4\n}").unwrap();
        l.set_screen_grid(16, 9);
        assert_eq!(l.board.visible().len(), 1);
        assert_eq!(l.board.hidden_count(), 1);
    }

    #[test]
    fn hints_of_their_own() {
        let text = "layout {\n    wifi col=0 row=0 width=3 height=3 hint=\"x\"\n    clock col=3 row=0 width=4 height=2 hint=\"Clock\"\n    calendar col=0 row=3 width=4 height=4 hint=\"fc\"\n    weather col=4 row=3 width=4 height=2 hint=\"xy\"\n    battery col=8 row=0 width=3 height=2 hint=\"b2\"\n    memory col=8 row=2 width=3 height=2 hint=\"w\"\n}\n";
        let (mut l, warnings) = Layout::parse(text).unwrap();
        let hint = |l: &Layout, k| l.board.get(id_of(l, k)).unwrap().hint.clone();
        assert_eq!(hint(&l, Kind::Wifi).as_deref(), Some("x"));
        assert_eq!(hint(&l, Kind::Battery).as_deref(), Some("b2"));
        assert_eq!(hint(&l, Kind::Clock), None, "upper case");
        assert_eq!(hint(&l, Kind::Calendar), None, "starts with f");
        assert_eq!(hint(&l, Kind::Weather), None, "x is taken");
        assert_eq!(hint(&l, Kind::Memory), None, "the start of the windows' wn");
        assert_eq!(warnings.len(), 4, "{warnings:?}");
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("clashes with \"x\" before it")),
            "{warnings:?}"
        );
        assert!(
            warnings
                .iter()
                .any(|w| w == "memory: hint \"w\" clashes with \"wn\" (windows)"),
            "{warnings:?}"
        );
        // Moving the widget keeps its hint in the file.
        let wifi = id_of(&l, Kind::Wifi);
        l.board.get_mut(wifi).unwrap().col = 11;
        assert!(
            l.render()
                .contains("col=11 row=0 width=3 height=3 hint=\"x\"")
        );
    }

    #[test]
    fn a_removed_widget_comes_back_as_it_was_in_the_file() {
        let text = "// mine\nlayout {\n    // the clock\n    clock col=0 row=0 width=4 height=2 {\n        seconds #true\n    }\n    calendar col=4 row=0 width=4 height=4\n}\n";
        let (mut l, _) = Layout::parse(text).unwrap();
        let before = l.render();
        let snap = l.board.snapshot();
        let clock = id_of(&l, Kind::Clock);
        l.board.remove(clock);
        let removed = l.render();
        assert!(!removed.contains("clock col"), "{removed}");
        l.board.restore(snap);
        assert_eq!(l.render(), before, "back, comment and settings and all");
        assert!(l.board.get(clock).is_some());
    }

    #[test]
    fn undoing_a_move_keeps_the_settings_changed_since() {
        let text = "layout {\n    clock col=0 row=0 width=4 height=2\n}\n";
        let (mut l, _) = Layout::parse(text).unwrap();
        l.render();
        let clock = id_of(&l, Kind::Clock);
        let snap = l.board.snapshot();
        l.board.get_mut(clock).unwrap().col = 3;
        l.settings_mut(clock)
            .unwrap()
            .push(("seconds".into(), KdlValue::Bool(true)));
        l.render();
        l.board.restore(snap);
        let p = l.board.get(clock).unwrap();
        assert_eq!(p.col, 0, "the place is undone");
        assert_eq!(p.settings.len(), 1, "the setting stays");
        let out = l.render();
        assert!(
            out.contains("col=0") && out.contains("seconds #true"),
            "{out}"
        );
    }

    #[test]
    fn undoing_an_add_takes_it_out_of_the_file() {
        let text = "layout {\n    clock col=0 row=0 width=4 height=2\n}\n";
        let (mut l, _) = Layout::parse(text).unwrap();
        l.set_screen_grid(16, 9);
        let before = l.render();
        let snap = l.board.snapshot();
        assert!(l.board.add(Kind::Calendar).is_some());
        assert!(l.render().contains("calendar"));
        l.board.restore(snap);
        assert_eq!(l.render(), before);
    }

    #[test]
    fn round_back_to_rect_keeps_the_minimum() {
        // A calendar shrunk to one round cell comes back at least 3x3, pushing the clock aside.
        let text = "grid columns=8 rows=6\nlayout {\n    calendar col=0 row=0 size=1 shape=\"round\"\n    clock col=1 row=0 width=4 height=2\n}\n";
        let (mut l, _) = Layout::parse(text).unwrap();
        let cal = id_of(&l, Kind::Calendar);
        assert!(l.board.toggle_shape(cal));
        let p = l.board.get(cal).unwrap();
        assert_eq!(p.shape, Shape::Rect);
        assert!(p.w >= 3 && p.h >= 3, "{}x{}", p.w, p.h);
        assert_eq!(l.board.hidden_count(), 0);
        assert!(l.board.visible().len() == 2);
    }

    #[test]
    fn round_stays_round_without_room() {
        // A 4x3 grid full of other widgets: no room for a 3x3 calendar.
        let text = "grid columns=4 rows=3\nlayout {\n    calendar col=0 row=0 size=1 shape=\"round\"\n    clock col=1 row=0 width=3 height=2\n    session col=0 row=2 width=4 height=1\n    brightness col=0 row=1 size=1 shape=\"round\"\n}\n";
        let (mut l, _) = Layout::parse(text).unwrap();
        let cal = id_of(&l, Kind::Calendar);
        assert!(!l.board.toggle_shape(cal));
        let p = l.board.get(cal).unwrap();
        assert_eq!((p.shape, p.w, p.h), (Shape::Round, 1, 1));
    }

    #[test]
    fn edits_keep_comments_and_formatting() {
        let text = "// my dash\ngrid columns=16 rows=9 // laptop\n\nlayout {\n    // the clock\n    clock    col=0 row=0 width=4 height=2\n    weird-thing col=1\n    calendar col=0 row=2 width=4 height=4 // month\n    tray col=5 row=0 width=2 height=1\n}\n";
        let (mut l, warnings) = Layout::parse(text).unwrap();
        assert_eq!(warnings, vec!["unknown widget `weird-thing`"]);
        assert_eq!(l.grid, Some((16, 9)));
        let clock = id_of(&l, Kind::Clock);
        assert!(l.board.can_place(clock, 6, 3, 4, 2));
        assert!(l.board.move_reflow(clock, 6, 3, (0, 1)));
        l.board.remove(id_of(&l, Kind::Tray));
        let cal = id_of(&l, Kind::Calendar);
        assert!(l.board.toggle_shape(cal));
        l.board.add(Kind::Session).unwrap();
        let out = l.render();
        assert!(out.contains("// my dash"), "{out}");
        assert!(out.contains("grid columns=16 rows=9 // laptop"), "{out}");
        assert!(out.contains("// the clock"), "{out}");
        assert!(
            out.contains("clock    col=6 row=3 width=4 height=2"),
            "{out}"
        );
        assert!(out.contains("weird-thing col=1"), "{out}");
        assert!(out.contains("// month"), "{out}");
        assert!(!out.contains("tray"), "{out}");
        assert!(
            out.contains("calendar col=0 row=2 size=4 shape=round")
                || out.contains("calendar col=0 row=2 size=4 shape=\"round\""),
            "{out}"
        );
        assert!(out.contains("session col="), "{out}");
        // And it parses back to the same widgets.
        let (back, _) = Layout::parse(&out).unwrap();
        assert_eq!(back.board.widgets.len(), 3);
        // A second save with no changes is byte-identical.
        let mut again = back.clone();
        assert_eq!(again.render(), out);
    }

    /// The command line takes the names config.kdl does: one list, not two.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_command_line_takes_the_config_names() {
        use clap::ValueEnum;
        let cli: Vec<String> = Kind::value_variants()
            .iter()
            .map(|k| k.to_possible_value().unwrap().get_name().to_string())
            .collect();
        let config: Vec<&str> = Kind::iter().map(Kind::name).collect();
        assert_eq!(cli, config);
    }

    #[test]
    fn widget_names_and_round_size_parse() {
        for kind in Kind::iter() {
            assert_eq!(Kind::from_str_opt(kind.name()), Some(kind));
        }
        // The names are what users' config.kdl files say: renaming a variant must not change one.
        let names: Vec<&str> = Kind::iter().map(Kind::name).collect();
        assert_eq!(
            names,
            [
                "clock",
                "calendar",
                "system-monitor",
                "windows",
                "claude-sessions",
                "wifi",
                "bluetooth",
                "battery",
                "volume",
                "brightness",
                "notifications",
                "tray",
                "media",
                "session",
                "clipboard",
                "weather",
                "memory",
                "disks",
                "network",
                "gpu",
                "claude-usage",
                "mascot",
                "keyboard-layout",
                "color-picker",
                "timer",
                "stopwatch",
                "notes",
                "privacy",
                "night-light",
                "removable-drives",
                "phone",
                "audio-devices",
                "sleep-timer",
                "pomodoro",
                "about",
                "niri-dash-info",
            ]
        );
        assert_eq!(Kind::from_str_opt("perf"), None);
        let (l, warnings) = Layout::parse("layout {\n  system-monitor col=0 row=0 width=4 height=3\n  volume col=4 row=0 size=2 shape=\"round\"\n}").unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(l.board.widgets[0].kind, Kind::SystemMonitor);
        assert_eq!(
            (
                l.board.widgets[1].kind,
                l.board.widgets[1].shape,
                l.board.widgets[1].w,
                l.board.widgets[1].h
            ),
            (Kind::Volume, Shape::Round, 2, 2)
        );
    }

    /// A clipboard widget is what turns the recording of the clipboard on, so that's the user's
    /// choice to make, not a default.
    #[test]
    fn default_layout_has_no_clipboard_history() {
        assert!(
            !grid()
                .board
                .widgets
                .iter()
                .any(|w| w.kind == Kind::Clipboard)
        );
    }

    #[test]
    fn default_header_lists_every_widget() {
        let text = Layout::default_text();
        let list: Vec<&str> = text
            .lines()
            .skip_while(|l| !l.starts_with("// Widgets:"))
            .take_while(|l| l.starts_with("//") && *l != "//")
            .collect();
        assert!(list.iter().all(|l| l.len() <= 99), "{list:?}");
        let names: Vec<&str> = list
            .iter()
            .flat_map(|l| {
                l.trim_start_matches("// Widgets:")
                    .trim_start_matches("//")
                    .split_whitespace()
            })
            .collect();
        let all: Vec<&str> = Kind::iter().map(Kind::name).collect();
        assert_eq!(names, all);
    }

    #[test]
    fn style_overrides_without_a_theme_node() {
        let (mut l, _) = Layout::parse("layout {\n}\n").unwrap();
        l.style_overrides = vec![("radius".into(), KdlValue::Integer(8))];
        let out = l.render();
        let (back, w) = Layout::parse(&out).unwrap();
        assert!(w.is_empty(), "{w:?}\n{out}");
        assert_eq!(back.style_overrides, l.style_overrides, "{out}");
    }

    #[test]
    fn a_float_is_not_a_whole_number() {
        let (l, w) = Layout::parse(
            "grid columns=8.0 rows=5\nlayout {\n  clock col=1.5 row=0\n  calendar col=2 row=0 width=3.0\n}\n",
        )
        .unwrap();
        assert_eq!(
            w,
            vec![
                "grid needs columns= and rows= (whole numbers)",
                "clock: col=1.5 is not a whole number",
                "clock: needs col= and row=",
                "calendar: width=3.0 is not a whole number",
            ]
        );
        assert_eq!(l.grid, None);
        // The calendar is placed, at the width it has without one.
        let calendar = &l.board.widgets[0];
        assert_eq!(calendar.kind, Kind::Calendar);
        assert_eq!(calendar.w, Kind::Calendar.info().default_size.0);
    }

    #[test]
    fn syntax_error_reports_line() {
        let err = Layout::parse("layout {\n  clock col=0 row=0\n  calendar col=\"\n}").unwrap_err();
        assert!(err.to_string().starts_with("line "), "{err}");
    }

    #[test]
    fn reflow_pushes_aside() {
        let mut l = grid();
        // The default layout fills 16x9 exactly; leave room to push into.
        l.set_screen_grid(16, 12);
        let clock = id_of(&l, Kind::Clock);
        // Onto the windows widget: the others make room.
        assert!(l.board.move_reflow(clock, 4, 0, (1, 0)));
        assert_eq!(
            l.board.visible().len(),
            l.board.widgets.len(),
            "nothing pushed off screen"
        );
        for a in l.board.visible() {
            assert!(
                l.board.can_place(a.id, a.col, a.row, a.w, a.h),
                "{a:?} overlaps"
            );
        }
    }

    #[test]
    fn reflow_into_a_free_gap_moves_nothing() {
        let mut l = grid();
        l.board.remove(id_of(&l, Kind::Windows));
        let moves = l
            .board
            .reflow(
                0,
                Rect {
                    col: 4,
                    row: 0,
                    w: 5,
                    h: 3,
                },
                (0, 1),
            )
            .unwrap();
        assert!(moves.is_empty());
    }

    #[test]
    fn reflow_fails_when_full() {
        let l = grid();
        // The grid is completely full; a 16x9 newcomer can't fit anywhere.
        assert!(
            l.board
                .reflow(
                    0,
                    Rect {
                        col: 0,
                        row: 0,
                        w: 16,
                        h: 9
                    },
                    (0, 1)
                )
                .is_none()
        );
    }

    #[test]
    fn timers_start_round() {
        for kind in Kind::iter().filter(|k| k.info().starts_round) {
            assert!(kind.info().can_be_round, "{kind:?}");
        }
        let (mut l, _) = Layout::parse("layout {\n}\n").unwrap();
        l.set_screen_grid(16, 9);
        let timer = l.board.add(Kind::Timer).unwrap();
        let p = l.board.get(timer).unwrap();
        assert_eq!((p.shape, p.w, p.h), (Shape::Round, ROUND_SIZE, ROUND_SIZE));
        let sw = l.board.add_at(Kind::Stopwatch, Turn::R0, 4, 0).unwrap();
        assert_eq!(l.board.get(sw).unwrap().shape, Shape::Round);
        // Made rectangular, a stopwatch says so in the file, or it would come back round.
        assert!(l.board.toggle_shape(sw));
        let out = l.render();
        assert!(
            out.lines()
                .any(|l| l.contains("stopwatch") && l.contains("shape=\"rect\"")),
            "{out}"
        );
        let (l, warnings) = Layout::parse(&out).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let shapes: Vec<_> = l.board.widgets.iter().map(|w| (w.kind, w.shape)).collect();
        assert_eq!(
            shapes,
            [(Kind::Timer, Shape::Round), (Kind::Stopwatch, Shape::Rect)]
        );
        // Without a shape, a timer in the file is round.
        let (l, _) = Layout::parse("layout {\n  timer col=0 row=0\n}\n").unwrap();
        assert_eq!(
            (l.board.widgets[0].shape, l.board.widgets[0].w),
            (Shape::Round, ROUND_SIZE)
        );
    }

    #[test]
    fn add_at_makes_room() {
        let mut l = grid();
        l.board.remove(id_of(&l, Kind::Media));
        l.board.remove(id_of(&l, Kind::Tray));
        // Without media and tray, 5x3 cells are free at (4,6): room for a 4x2 weather.
        let id = l.board.add_at(Kind::Weather, Turn::R0, 4, 6).unwrap();
        assert!(l.board.get(id).is_some());
        for a in l.board.visible() {
            assert!(
                l.board.can_place(a.id, a.col, a.row, a.w, a.h),
                "{a:?} overlaps"
            );
        }
    }

    #[test]
    fn theme_is_written_back() {
        let (mut l, _) =
            Layout::parse("// hi\ntheme colorscheme=\"light\"\nlayout {\n}\n").unwrap();
        assert_eq!(
            (l.colorscheme.as_str(), l.style.as_str()),
            ("light", "default")
        );
        l.style = "compact".into();
        let out = l.render();
        assert!(
            out.contains("theme colorscheme=\"light\" style=\"compact\""),
            "{out}"
        );
        assert!(out.contains("// hi"), "{out}");
        let (back, _) = Layout::parse(&out).unwrap();
        assert_eq!(
            (back.colorscheme.as_str(), back.style.as_str()),
            ("light", "compact")
        );
    }

    #[test]
    fn full_grid_moves_any_size() {
        // The default layout fills the 16x9 grid exactly: only a re-pack can make room.
        let mut l = grid();
        assert_eq!(
            l.board.widgets.iter().map(|w| w.w * w.h).sum::<i32>(),
            16 * 9
        );
        let cases = [
            (Kind::Clock, 4, 0),
            (Kind::Windows, 0, 0),
            (Kind::Wifi, 0, 6),
            (Kind::Calendar, 9, 3),
            (Kind::Volume, 0, 0),
        ];
        for (kind, col, row) in cases {
            let id = id_of(&l, kind);
            let t = web_time::Instant::now();
            assert!(
                l.board.move_reflow(id, col, row, (0, 1)),
                "{kind:?} to {col},{row}"
            );
            assert!(
                t.elapsed() < std::time::Duration::from_millis(500),
                "{kind:?} took {:?}",
                t.elapsed()
            );
            assert_eq!(
                l.board.visible().len(),
                l.board.widgets.len(),
                "all still on screen after {kind:?}"
            );
            for a in l.board.visible() {
                assert!(
                    l.board.can_place(a.id, a.col, a.row, a.w, a.h),
                    "{a:?} overlaps after {kind:?}"
                );
            }
            let p = l.board.get(id).unwrap();
            assert_eq!((p.col, p.row), (col, row));
        }
    }

    /// Experiment (run with --ignored --nocapture): every widget to every position in the full
    /// default grid; prints how often a re-flow is found and how long it takes.
    #[test]
    #[ignore]
    fn reflow_coverage() {
        let base = grid();
        let (mut ok, mut total, mut worst) = (0, 0, std::time::Duration::ZERO);
        let (mut shrunk, mut lost) = (0, 0);
        let mut fails = Vec::new();
        for w in base.board.widgets.clone() {
            for row in 0..=base.board.rows - w.h {
                for col in 0..=base.board.cols - w.w {
                    let t = web_time::Instant::now();
                    let sol = base.board.reflow(
                        w.id,
                        Rect {
                            col,
                            row,
                            w: w.w,
                            h: w.h,
                        },
                        (0, 1),
                    );
                    let found = sol.is_some();
                    let loss: i32 = sol
                        .iter()
                        .flatten()
                        .map(|(i, r)| {
                            base.board
                                .get(*i)
                                .map(|p| p.w * p.h - r.w * r.h)
                                .unwrap_or(0)
                        })
                        .sum();
                    if loss > 0 {
                        shrunk += 1;
                        lost += loss;
                    }
                    worst = worst.max(t.elapsed());
                    total += 1;
                    if found {
                        ok += 1;
                    } else {
                        fails.push((w.kind, col, row));
                    }
                }
            }
        }
        println!("reflow found for {ok}/{total} moves; slowest {worst:?}");
        println!(
            "{shrunk} needed shrinking, {:.1} cells lost on average when they did",
            lost as f32 / shrunk.max(1) as f32
        );
        println!("some failures: {:?}", &fails[..fails.len().min(12)]);
    }

    #[test]
    fn style_overrides_round_trip() {
        let (mut l, w) =
            Layout::parse("theme colorscheme=\"nord\" style=\"soft\"\nlayout {\n}\n").unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert!(l.style_overrides.is_empty());
        l.style_overrides = vec![
            ("radius".into(), KdlValue::Integer(12)),
            ("motion".into(), KdlValue::Float(0.6)),
        ];
        let out = l.render();
        let (mut back, w) = Layout::parse(&out).unwrap();
        assert!(w.is_empty(), "{w:?}\n{out}");
        assert_eq!(back.style_overrides, l.style_overrides, "{out}");
        assert!(out.contains("radius 12"), "{out}");
        // Changing one keeps the other line untouched; clearing removes the block.
        back.style_overrides[0].1 = KdlValue::Integer(16);
        let out2 = back.render();
        assert!(
            out2.contains("radius 16") && out2.contains("motion 0.6"),
            "{out2}"
        );
        let (mut back2, _) = Layout::parse(&out2).unwrap();
        back2.style_overrides.clear();
        let out3 = back2.render();
        assert!(!out3.contains('{') || !out3.contains("radius"), "{out3}");
        assert!(
            out3.contains("theme colorscheme=\"nord\" style=\"soft\""),
            "{out3}"
        );
        let (b3, w3) = Layout::parse(&out3).unwrap();
        assert!(w3.is_empty() && b3.style_overrides.is_empty(), "{out3}");
    }

    #[test]
    fn widget_settings_round_trip() {
        use crate::widget_settings::{Opt, get_bool, get_int, set};
        let text = "layout {\n    // my clock\n    clock col=0 row=0 width=4 height=2\n    calendar col=4 row=0 width=4 height=4 {\n        // Mondays!\n        week-numbers #true\n    }\n}\n";
        let (mut l, w) = Layout::parse(text).unwrap();
        assert!(w.is_empty(), "{w:?}");
        let cal = l.board.widgets[1].id;
        assert!(get_bool(
            &l.board.widgets[1].settings,
            Opt::WeekNumbers,
            false
        ));
        let clock = l.board.widgets[0].id;
        let v = l.settings_mut(clock).unwrap();
        set(v, Opt::Hours, KdlValue::Integer(12), false);
        set(v, Opt::Seconds, KdlValue::Bool(false), false);
        let out = l.render();
        assert!(
            out.contains("    clock col=0 row=0 width=4 height=2 {\n        hours 12\n        seconds #false\n    }\n"),
            "{out}"
        );
        // Untouched widget keeps its block and comment exactly.
        assert!(
            out.contains("        // Mondays!\n        week-numbers #true\n    }"),
            "{out}"
        );
        let (mut back, w) = Layout::parse(&out).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(
            get_int(&back.board.widgets[0].settings, Opt::Hours, false),
            12
        );
        // Back to defaults: the block goes away.
        let v = back.settings_mut(back.board.widgets[0].id).unwrap();
        set(v, Opt::Hours, KdlValue::Integer(24), false);
        set(v, Opt::Seconds, KdlValue::Bool(true), false);
        let out2 = back.render();
        assert!(
            out2.contains("    clock col=0 row=0 width=4 height=2\n"),
            "{out2}"
        );
        assert!(back.board.get(cal).is_some());
        // Dropping the first of two lines keeps the second on its own line.
        let (mut l, _) = Layout::parse("layout {\n    clock col=0 row=0 {\n        seconds #false\n        date #false\n    }\n}\n").unwrap();
        let id = l.board.widgets[0].id;
        set(
            l.settings_mut(id).unwrap(),
            Opt::Seconds,
            KdlValue::Bool(true),
            false,
        );
        let out3 = l.render();
        assert!(out3.contains(" {\n        date #false\n    }\n"), "{out3}");
        // Unknown settings warn but survive.
        let (_, w) =
            Layout::parse("layout {\n    clock col=0 row=0 { colour \"red\" }\n}\n").unwrap();
        assert_eq!(w.len(), 1, "{w:?}");
    }

    #[test]
    fn reset_keeps_one_widget_per_line() {
        let text = "theme colorscheme=\"nord\" style=\"soft\"\nlayout {\n    clock col=0 row=0 width=4 height=2\n}\n";
        let (mut l, _) = Layout::parse(text).unwrap();
        l.reset();
        let out = l.render();
        assert!(out.contains("layout {\n"), "{out}");
        for w in &l.board.widgets {
            assert!(
                out.lines()
                    .any(|line| line.trim_start().starts_with(w.kind.name())),
                "{} not on its own line:\n{out}",
                w.kind.name()
            );
        }
        let (back, warnings) = Layout::parse(&out).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(back.board.widgets.len(), l.board.widgets.len());
    }

    #[test]
    fn removing_the_first_widget_keeps_line_breaks() {
        let text = "layout {\n    clock col=0 row=0 width=4 height=2\n    calendar col=4 row=0 width=4 height=4\n}\n";
        let (mut l, _) = Layout::parse(text).unwrap();
        let clock = l
            .board
            .widgets
            .iter()
            .find(|w| w.kind == Kind::Clock)
            .unwrap()
            .id;
        l.board.remove(clock);
        let out = l.render();
        assert!(out.contains("layout {\n    calendar"), "{out}");
    }

    #[test]
    fn font_override_round_trips() {
        let (mut l, _) =
            Layout::parse("theme colorscheme=\"nord\" style=\"sharp\"\nlayout {\n}\n").unwrap();
        l.style_overrides = vec![
            (
                "font-family".into(),
                KdlValue::String("JetBrains Mono".into()),
            ),
            ("glass".into(), KdlValue::Bool(true)),
            ("card-opacity".into(), KdlValue::Float(0.85)),
        ];
        let out = l.render();
        let (back, w) = Layout::parse(&out).unwrap();
        assert!(w.is_empty(), "{w:?}\n{out}");
        assert_eq!(back.style_overrides, l.style_overrides, "{out}");
    }

    fn rects(l: &Layout) -> Vec<(u32, Rect)> {
        l.board.widgets.iter().map(|w| (w.id, w.rect())).collect()
    }

    /// Every widget shows: inside the grid and on top of no other.
    fn all_shown(l: &Layout) {
        assert_eq!(
            l.board.visible().len(),
            l.board.widgets.len(),
            "{:?}",
            rects(l)
        );
    }

    #[test]
    fn grid_parses() {
        let (l, w) = Layout::parse("grid columns=8 rows=5\nlayout {\n}\n").unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!((l.grid, l.board.cols, l.board.rows), (Some((8, 5)), 8, 5));

        let (l, _) = Layout::parse("layout {\n}\n").unwrap();
        assert_eq!(l.grid, None, "no grid node: the screen decides");

        let (l, w) = Layout::parse("grid columns=100 rows=1\nlayout {\n}\n").unwrap();
        assert_eq!(l.grid, Some((*COLUMNS.end(), *ROWS.start())));
        assert_eq!(
            w,
            vec!["grid columns must be 4 to 48", "grid rows must be 3 to 32"]
        );

        let (l, w) = Layout::parse("grid columns=8\nlayout {\n}\n").unwrap();
        assert_eq!(l.grid, None);
        assert_eq!(w, vec!["grid needs columns= and rows= (whole numbers)"]);
    }

    #[test]
    fn cell_size_is_gone() {
        let (l, w) = Layout::parse("cell-size 90\nlayout {\n}\n").unwrap();
        assert_eq!(l.grid, None);
        assert_eq!(w.len(), 1);
        assert!(w[0].contains("`grid columns=… rows=…`"), "{w:?}");
    }

    #[test]
    fn misfit_shrinks_to_fit() {
        let text = "layout {\n    clock col=0 row=0 width=4 height=4\n    calendar col=10 row=0 width=5 height=5\n}\n";
        let (mut l, _) = Layout::parse(text).unwrap();
        l.set_screen_grid(16, 9);
        let clock = l.board.get(id_of(&l, Kind::Clock)).unwrap().rect();
        let refit = l.set_grid(Some((8, 4)));
        assert!(refit.evicted.is_empty(), "{refit:?}");
        assert_eq!(refit.moved, 1);
        all_shown(&l);
        assert_eq!(l.board.get(id_of(&l, Kind::Clock)).unwrap().rect(), clock);
        let cal = l.board.get(id_of(&l, Kind::Calendar)).unwrap();
        assert_eq!((cal.col, cal.row, cal.w, cal.h), (4, 0, 4, 4));
    }

    #[test]
    fn eviction_goes_by_reading_order() {
        // Room for one of the two, even at their minimum sizes; the first in reading order of
        // where they were gets it.
        let evicted = |text: &str| {
            let (mut l, _) = Layout::parse(text).unwrap();
            l.set_screen_grid(16, 9);
            let refit = l.set_grid(Some((8, 4)));
            all_shown(&l);
            assert_eq!(refit.moved, 1);
            assert_eq!(refit.evicted.len(), 1);
            assert_eq!(l.board.widgets.len(), 2);
            (refit.evicted[0].kind, refit.message().unwrap())
        };
        assert_eq!(
            evicted(
                "layout {\n    clock col=0 row=0 width=4 height=4\n    wifi col=0 row=5 width=3 height=4\n    calendar col=8 row=0 width=4 height=4\n}\n"
            ),
            (Kind::Wifi, "Removed Wi-Fi: no room".into())
        );
        assert_eq!(
            evicted(
                "layout {\n    clock col=0 row=0 width=4 height=4\n    wifi col=8 row=0 width=3 height=4\n    calendar col=0 row=5 width=4 height=4\n}\n"
            ),
            (Kind::Calendar, "Removed Calendar: no room".into())
        );
    }

    #[test]
    fn smaller_grid_fits_or_evicts() {
        let mut l = grid();
        let before = rects(&l);
        let refit = l.set_grid(Some((8, 5)));
        all_shown(&l);
        assert!(!refit.evicted.is_empty());
        assert_eq!(l.board.widgets.len() + refit.evicted.len(), before.len());
        // What showed on the small grid already stays put.
        for (id, r) in before {
            if r.inside(8, 5) {
                assert_eq!(l.board.get(id).map(Placed::rect), Some(r));
            }
        }
        // Evicted widgets are gone from the file too.
        let out = l.render();
        let (back, _) = Layout::parse(&out).unwrap();
        assert_eq!(back.board.widgets.len(), l.board.widgets.len(), "{out}");
        assert_eq!(back.grid, Some((8, 5)));
    }

    #[test]
    fn growing_the_grid_moves_nothing() {
        let mut l = grid();
        let before = rects(&l);
        let refit = l.set_grid(Some((20, 12)));
        assert!(!refit.changed(), "{refit:?}");
        assert_eq!(rects(&l), before);
        l.set_grid(Some((8, 5)));
        let small = rects(&l);
        assert!(!l.set_grid(Some((9, 5))).changed());
        assert!(!l.set_grid(Some((9, 7))).changed());
        assert_eq!(rects(&l), small);
    }

    #[test]
    fn automatic_grid_hides_instead() {
        let mut l = grid();
        l.set_grid(Some((16, 9)));
        let before = rects(&l);
        // Back to automatic, then a small screen: hidden, not moved or removed.
        assert!(!l.set_grid(None).changed());
        l.set_screen_grid(8, 5);
        assert!(l.board.hidden_count() > 0);
        assert_eq!(rects(&l), before);
    }

    #[test]
    fn reload_with_another_grid_refits() {
        let config = |text: &str| Config {
            rev: Rev::default(),
            file: ConfigFile::open(parse_doc(text).unwrap()),
        };
        let mut l = grid();
        let same = config(&Layout::default_text());
        assert!(!l.reload(&same).0.changed(), "same file, nothing to fit");
        let text = Layout::default_text().replace("layout {", "grid columns=8 rows=5\nlayout {");
        let (refit, _) = l.reload(&config(&text));
        assert!(!refit.evicted.is_empty());
        assert_eq!((l.board.cols, l.board.rows), (8, 5));
        all_shown(&l);
        // Reading it again changes nothing more.
        let written = l.render();
        assert!(!l.reload(&config(&written)).0.changed());
    }

    #[test]
    fn grid_round_trips_keeping_comments() {
        // An existing node is updated in place, with its comments.
        let text = "// my dash\n// small screen\ngrid columns=16 rows=9 // laptop\n\nlayout {\n    clock col=0 row=0 width=4 height=2\n}\n";
        let (mut l, _) = Layout::parse(text).unwrap();
        assert_eq!(l.render(), text, "unchanged: written as it was");
        l.set_grid(Some((10, 6)));
        let out = l.render();
        assert_eq!(
            out,
            text.replace("columns=16 rows=9", "columns=10 rows=6"),
            "{out}"
        );
        let (mut back, _) = Layout::parse(&out).unwrap();
        assert_eq!(back.grid, Some((10, 6)));
        assert_eq!(back.render(), out);
        // Back to automatic: the node goes, the comments above it stay.
        l.set_grid(None);
        let out = l.render();
        assert!(!out.contains("grid"), "{out}");
        assert!(out.contains("// my dash\n// small screen\n"), "{out}");
        assert_eq!(Layout::parse(&out).unwrap().0.grid, None);

        // Without a node, one is added after the theme.
        let mut l = grid();
        l.set_grid(Some((12, 7)));
        let out = l.render();
        assert!(
            out.contains("style=\"default\"\n\ngrid columns=12 rows=7\n\n"),
            "{out}"
        );
        let (mut back, w) = Layout::parse(&out).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(back.grid, Some((12, 7)));
        assert_eq!(back.render(), out);

        // An old cell-size line is replaced, keeping its comment.
        let (mut l, _) =
            Layout::parse("// size\ncell-size 90\nlayout {\n    clock col=0 row=0\n}\n").unwrap();
        l.set_grid(Some((12, 7)));
        let out = l.render();
        assert!(
            out.starts_with("// size\ngrid columns=12 rows=7\nlayout {"),
            "{out}"
        );
        assert!(Layout::parse(&out).unwrap().1.is_empty());
    }
}
