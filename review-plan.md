# Plan: address the review comments in `stash@{0}` and `nits.md`

## Context

`stash@{0}` (on `abdae87`) holds a code review: TODO comments in `build.rs`, `src/files.rs`,
`src/gpu.rs`, `src/layout.rs` and `src/nav.rs`, plus some changes made directly:
- `KindInfo::new_shape` renamed to `initial_shape`;
- imports merged per crate in `anneal.rs`, `gpu.rs` and `mascots.rs`;
- four `#[allow(..)]` removed: `kde.rs` `disallowed_types`, `notifications.rs`
  `too_many_arguments`, `testing.rs` `type_complexity`, `anneal.rs` `too_many_arguments`;
- one accidental change: `files.rs` line 1, "Where" became "where".

`nits.md` (untracked) adds UI behaviour bugs, a Slint cleanup, the follow-up to the removed
`allow`s, and moving `affinity.rs` into `autolayout/`.

The key item is the `files.rs` writer: a `OnceLock` holding a thread fed by a channel of
raw-byte jobs. It counts as solved only once it makes the design simpler.

Decisions made with the user:
- The writer becomes a **system-crate applet** that the dashboard reaches through the
  existing `Sink<Command>`.
- It owns config.kdl's **KDL document**, and changes reach it as **semantic ops**.
- It also takes over the config watcher.
- `nits.md` is in scope.

TODO comments from the stash are not committed. Each step removes the ones it addresses.

## Sequence

The order: small, local steps first. Then the code that the store work will rewrite gets
cleaned up before it moves. Then the store. Then the UI behaviour. The Slint reorganisation
comes last, because it moves the most code and would conflict with everything else.

### 1. Baseline from the stash, and the removed `allow`s (nits item 5)
- `git stash apply stash@{0}`. Keep the `initial_shape` rename and the import merges. Undo
  the "where" typo. Remove the TODO lines as their steps land; keep them out of commits.
- The removed `allow`s break clippy, so fix them in this commit:
  - `src/app/testing.rs` `Harness::draw`: return a named struct
    `Repaint { bounds: Area, parts: Vec<Area> }` (with `Area { x, y, w, h }`) instead of
    nested tuples. Update its callers in `src/app/snapshot.rs` and the tests.
  - `src/autolayout/anneal.rs` `propose_move`: the read-only arguments (`items`,
    `active`, `floor`, `rects`, `cells`, grid, `radius`) become one borrowed
    `Board<'a>` built once per anneal run (like Bevy's `SystemParam`). `propose_move`
    becomes `Board::propose(&self, rng)`.
  - `crates/system/src/sources/kde.rs` `run_script`: the script counter moves into whoever
    owns the KWin connection (a `Scripts { conn, next: u64 }` passed as `&mut`), so there is
    no static atomic. If the callers run concurrently and can't share a `&mut`, fall back to
    `#[allow(clippy::disallowed_types, reason = "…")]`.
  - `crates/system/src/sources/notifications.rs` `notify`: the spec fixes the D-Bus
    signature `susssasa{sv}i`, and zbus maps each argument one to one, so a struct would
    change the wire signature. Use
    `#[allow(clippy::too_many_arguments, reason = "org.freedesktop.Notifications.Notify: arguments fixed by the spec")]`.
- Verify: `cargo clippy --all-targets` (root and `crates/system`), `cargo test`.

### 2. Move `affinity.rs` into the autolayout module (nits item 6)
- `git mv src/affinity.rs src/autolayout/affinity.rs`. Change `mod affinity` from
  `src/lib.rs` to `src/autolayout.rs`, and update the paths in `autolayout.rs:931` and
  `anneal.rs`.
- While there, check `src/zones.rs` and `src/cowfile.rs` for the same pattern (a file used
  by only one module) and move them only if they clearly belong.

### 3. `build.rs`
- Rename `Git` (it is the checkout, not git) to `Checkout`.
- `watch()`: a `const GIT_PATHS: &[&str] = &["HEAD", "index", "packed-refs"]`, mapped
  through `self.run(&["rev-parse", "--git-path", p])`, then `self.dir.join`, then
  collected, with the branch ref chained on. This removes the `path` closure and the
  `vec![]` of repeated calls.
- Verify: `touch` the index, then `cargo build -vv` shows the rerun.

### 4. `layout.rs` types
- `Group::name` via strum: `#[derive(IntoStaticStr, EnumIter)]` with
  `#[strum(to_string = …)]` only where needed. The names stay byte-identical, because
  `state.json`'s `palette_hidden` stores them. Replace `Group::ALL` with `Group::iter()`
  if nothing needs it to be `const`.
- Remove `number()`. `int()` takes only `KdlValue::Integer` (`i32::try_from`) and warns
  "expected a whole number" on a float. `float()` takes `Float`, and `Integer` too (exact
  widening, so `radius=8` works). `Look::set` in `src/theme.rs:219` reads per variable:
  `FontWeightDisplay` through `int`, the rest through `float`.
- Behaviour change: `col=2.0` now gives a warning instead of being rounded. Add a test.

### 5. `gpu.rs`: typed errors, no `Rc` in the API
- Remove `type Error = Box<dyn …>`. `GpuError` holds its sources instead of strings:
  `Load(#[source] egl::LoadError<…>)`, `Window(#[from] wayland_egl::Error)`,
  `Renderer(#[source] slint::PlatformError)`.
- Slint's `OpenGLInterface` signature requires `Box<dyn Error + Send + Sync>`. Write that
  type out only in the `impl`, and map with `GpuError::Egl(..)` so the box always holds a
  `GpuError`.
- `Gl::new`/`offscreen` return `Result<Gl>`. `GpuWindow::new(gl: Gl)` takes ownership and
  holds the only `Rc<Gl>`, shared with its `GlHandle`. The shell's `Backend::Gpu` and
  `Egl` (`src/shell.rs:177,777`) drop their `Rc<Gl>` and attach/detach through
  `GpuWindow` methods.
- `Rc<GpuWindow>` stays, because Slint's `Window::new(Weak<dyn WindowAdapter>)` requires
  it. Callers to update: `src/app/wayland.rs:482` and `src/app/snapshot.rs:96`.
- Sweep the crate for the same pattern:
  `rg 'Box<dyn .*Error|map_err\(\|e\| .*to_string\(\)\)|Error\(String\)'`. For example,
  `app::Error::Ui(String)` should wrap `slint::PlatformError`, and xtask's
  `type Result<T> = Result<T, String>` gets a thiserror enum. `Layout::parse`'s `String`
  error is left for step 7, where it becomes the store's `SyntaxError`.
- Verify: `cargo clippy`, `NIRI_DASH_RENDERER=gpu niri-dash snapshot` offscreen, and the
  error message for a missing libEGL still names the cause.

### 6. `nav.rs`: a fixed hint per kind
- Add `hint: &'static str` to `KindInfo`: a short, fixed label for each kind. A unit test
  checks that no built-in hint is a prefix of another and that none starts with `f` or `q`.
- Several widgets of one kind get numbers in id order (`clo1`, `clo2`), and a lone one
  goes bare.
- `hint="…"` in config.kdl stays. `check_hints` in `layout.rs:682` also refuses one that
  clashes with a built-in hint.
- Delete `name_key`, `unique_prefix`, the second pass that relabels groups, and the
  two-letter fallback search. `assign_hints` becomes a few lines.
- Fix the module doc, which says labels are unique prefixes. Update the manual page on
  hints (`book/`) and the hint tests in `nav.rs`, `layout.rs::hints_of_their_own` and the
  stress run.

### 7. The config store: a system-crate applet with semantic ops  (largest step, 8 commits)

**Design.**
- A new applet `crates/system/src/store.rs` (with `store/{kdl,file,core,actor,state}.rs`)
  owns config.kdl and state.json. The UI keeps its in-memory model (`Layout`: reflow,
  refit, undo) and sends short semantic ops through the existing `App.tx`.
- `App::save_layout()` already sits at the end of every UI edit. There,
  `Layout::changes()` turns the difference from what was last *told* to the store into
  ops. `told` only advances when `tx.send` returns `Ok`, so a dropped batch is resent with
  the next save. That settles the concern about the non-blocking `Sink`.

```rust
pub enum Command { Config { rev: Rev, ops: Vec<Op> }, State(StateOp), Watch(Vec<PathBuf>) }
pub enum Event   { Config(Box<Config>), Broken(SyntaxError), ThemeFiles }
pub enum Op {
    Add { id: WidgetId, before: Option<WidgetId>, widget: Widget }, Remove(WidgetId),
    Place { id, at: Rect, shape, default_shape }, Pin { id, pinned },
    Settings { id, values: Vec<(String, KdlValue)> },   // already default-stripped by widget_settings
    Theme { colorscheme, style }, StyleOverrides(Vec<(String, KdlValue)>), Grid(Option<(i32, i32)>),
}
pub enum StateOp { Dnd(..), Timer { .. }, Colors(Vec<String>), NightLight(..), Pomodoro(..), PaletteHidden(..) }
pub struct Config { rev: Rev, doc: KdlDocument, ids: Vec<WidgetId>, next_id: WidgetId }
```

- **The race fix** is one pure function, `Core::sync(disk)`, which runs before every write.
  - If the file on disk differs from `last_known` (what the store last read or wrote),
    someone else edited it.
  - The disk version wins: the store adopts it, raises `Rev`, matches widget ids (today's
    `Layout::replace` matching moves here) and reports `Event::Config`.
  - Ops carrying an older `Rev` are dropped.
  - This also replaces the "was it our own write?" `VecDeque` with one comparison.
- **Widget identity.**
  - The store assigns `WidgetId`s at open and on reload. The UI assigns ids to the widgets
    it adds, counting up from `Config.next_id`, and the revision fence prevents collisions.
  - Ops look up node indices through `ids` when they are applied, so shifting indices don't
    matter.
  - `Remove` keeps the node in a graveyard, and an `Add` of the same id brings back the
    original node, comments included, before the `before` widget's node. So undo no longer
    needs `Snapshot.doc`.
- **The actor** has one `select!` loop: commands, file events and one deadline.
  - Edits settle for 300 ms; file events wait 50 ms for editors that save in several steps.
    That one deadline replaces both the night-light save timer and the write-behind thread.
  - It writes with `spawn_blocking(write_atomic)`.
  - When its last sender drops, it does one final sync and ends.
- **Startup**: `store::open(paths, default)` reads both files with plain `std::fs` on the UI
  thread, before the UI is built. That read gives `Saved` to the UI and `Opened` to the
  actor, so both start from the same ids.
- **Shutdown**: `Control::Quit` stops calling `process::exit`. It ends the loop, `App`
  drops, the router ends, the store syncs, and `serve` waits on `System.stopped`
  (`Stopped::wait(2s)`). This also fixes the lost write that `exit(0)` causes today.
- **Wasm**: the sim ignores `Store` commands. The demo no longer keeps edits across
  reloads (the reviewer accepted this). The book pages that promise it, and "Start over"
  in `web/index.html`, get updated.
- **Tests**: `MockSystem` gets `store: Core` and applies ops in memory. The Harness reads
  `config_text()` from it, with no disk and no flush. Disk and watcher behaviour is tested
  in the system crate with temp dirs, as an actor test: queue, drop the sender, await,
  assert.
- **Moves to the system crate**: the KDL edit helpers (`set_prop`, `write_widget`,
  `write_children`, `write_grid`, `theme_node`, `one_per_line`, … and `int`/`float` from
  step 4), `Shape`, `Rect`, `State`, the path helpers (`paths.rs`), the watcher code, and
  the id matching. Kinds, parsing into `Layout`, `widget_settings` and the grid algorithms
  stay in the main crate. No new crate.
- **Deleted**:
  - `src/files.rs`, all of it: writer thread, `Job`, `OnceLock`, `write_later`, `flush`,
    `read`, `exists`, `list`, the localStorage backend and `clear`;
  - `src/state.rs`;
  - `watch_config` and the `config-watch` thread;
  - `Watched` (`Arc<Mutex>`), `App.written`, `App.config_broken`, `App.watched` and
    `Input::ConfigChanged`;
  - `Layout.doc`, `Placed.node`, `Snapshot.doc`, `render()`, `save()` and
    `load_from_disk`;
  - the night-light save `Timer`, and the three `flush()` calls (`cli.rs`, `testing.rs`,
    `probe.rs`);
  - `probe::seed_config`.
- **Simplification, by the numbers**:
  - persistence threads: 2 → 0;
  - globals and locks: 2 → 0;
  - code paths that write config.kdl: 2 → 1;
  - flush points: 3 → 0;
  - UI persistence timers: 1 → 0;
  - UI code that builds whole files: 2 → 0.
  - Lines of code stay about level, because the KDL helpers move rather than vanish. The
    win is in the machinery.
- The later review notes in `src/app.rs` are covered here:
  - `Watched` → "make it a watch channel": the store takes the list of theme files to watch
    as messages, and `Watched` is deleted.
  - `update_state` → "no function passing, an enum with the operations": `StateOp`.
- Notes (`src/app/notes.rs`) and `theme::install_bundled` stay out of the store: the UI is
  their only reader and writer. They use `std::fs` plus `paths::write_atomic` directly
  (`create_new` instead of a separate exists check).

**Commits.**
1. Move `Shape`, `Rect`, `State`, the KDL helpers and the path helpers into the system
   crate, with re-exports. No behaviour change. Add `kdl` as a workspace dependency, and
   make `dirs` one for all targets.
2. Add `ConfigFile` and `Op`, used inside `Layout` for now: `render()` becomes
   `file.apply(changes())`, and `Placed.node` and `Snapshot.doc` go. **Gate:** every
   existing text test in `layout.rs` passes unchanged, since they show that op-based saving
   writes the same text. Also run `tests/edit` and `cargo run -- stress --headless --ops 3000`.
3. Add `StateOp` and `State::apply`. `App::save_state(op)` replaces `update_state` at the
   six call sites; saving still goes through `state::save` for now.
4. Add the store applet: `Core::sync`, the actor with watcher and deadline, the router
   spawning and awaiting it, `Stopped`, the mock's `Core`, and the sim's ignore arm. The UI
   ignores its events for now. Tests: the Core cases (revision fence, external edit wins,
   refused while broken, id matching) and actor tests with `start_paused`.
5. config.kdl goes through the store. `build()` takes `Saved`. Delete `Watched`,
   `watch_config`, `Input::ConfigChanged`, `written`, `config_broken`, `render` and `save`.
   The Harness reads config from the mock.
6. state.json goes through the store. Delete `src/state.rs` and the night-light save timer.
7. Shutdown: Quit ends the loop and `serve` waits on `Stopped`. Delete the writer,
   `flush`, `Job` and the `OnceLock`. Add a test that the `App` is really dropped when the
   Harness is (a leaked `Rc<App>` would hang shutdown for the full timeout).
8. Delete `src/files.rs`. theme, notes, desktop, sleeper and stress use
   `std::fs`/`paths::*`. Update wasm and `web.rs`.
9. Web persistence: a second thin shell around the same `Core`, run with `spawn_local` from
   the sim.
   - It reads and writes localStorage under the same `niri-dash:<path>` keys, writing right
     away.
   - The browser's `storage` event feeds `Core::sync`, which plays the part of the desktop
     watcher across tabs.
   - `store::open` reads localStorage synchronously at startup.
   - A `Reset` store command replaces `files::clear()` for `?reset` / "Start over".
   - There is no shared backend trait. The book pages and `web/index.html` stay as they are.
   - Verify: wasm build, then in `trunk serve` make an edit, reload and see it kept. Open
     two tabs and confirm that an edit in one shows in the other, and that "Start over"
     resets.

**Accepted trade-offs**:
- An external edit made while the user is dragging wins, and the UI jumps to it.
- Writes land up to 300 ms later.
- In state.json, two processes (dashboard and standalone app) are still last-writer-wins
  per file, as today. config.kdl is protected by the check before writing.

**Hand check** with `NIRI_DASH_HOME=target/try`:
- edit in the UI;
- edit config.kdl in an editor while the dashboard is open;
- do both at once;
- run `niri-dash quit` right after an edit, and confirm the edit was saved;
- restart, and confirm do-not-disturb, the timer and night light come back.

### 8. UI behaviour (nits items 1–3)
- **The settings card doesn't open the sidebar.** `App::open_settings`
  (`src/app/edit.rs:427`) and `app.slint:610` ("the sidebar is open whenever the settings
  are") tie the two together. Decouple them. Remove the leftovers of widget settings shown
  in the sidebar (`app.slint:162` and `:258` comments and their properties, and the
  `Tab s` hints at `:880`/`:893` if they are now wrong).
- **A click selects a widget, as `f` does.** Route a pointer press on a tile through the
  same path as a hint selection (`src/app/nav.rs`). A press that turns into a drag or long
  press (`hold.rs`) still selects first.
- **Tab stays inside the settings card**; only Esc leaves it. The card's Tab handling is
  around `app.slint:1071` and `:1481`. Wrap at the ends instead of handing off to the
  widgets. Update the key-hint rows (`app.slint:854–900`) and the tips' lower line.
- Verify: Harness tests for each behaviour (click selects, Tab wraps in the card, the
  settings card leaves `drawer-open` false). Then the stress run, and one look at the
  real app via `/run`.

### 9. Slint reorganisation (nits item 4)  (last)
- Dissolve `ui/common.slint` (1414 lines) and slim `ui/app.slint` (2511 lines) by what
  things look like and where they sit:
  - `ui/controls/`: switch, stepper, slider, button, text field, chips;
  - `ui/lists.slint`: scrolling list, reveal, rows;
  - `ui/sidebar.slint`: drawer, tabs, choices with previews;
  - `ui/settings-card.slint`;
  - `ui/edit/`: palette, arrange, key hints, tips;
  - `ui/overlays.slint`: toast, menus.
- Reusable pieces that grew inside `ui/widgets/*.slint` move into `controls/` and
  `lists.slint`.
- Purely structural: no visual change.
- Verify: snapshot every sidebar tab and the full dashboard in the mock (`niri-dash
  snapshot --mock`) before and after, and compare the PNGs pixel for pixel. Also run the
  wasm build and the a11y tree dump (`scripts/atspi-dump.sh`).

## Verification (every step)
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` for the root and
  `crates/system`, and `cargo test --workspace`.
- The wasm build: `cargo build --target wasm32-unknown-unknown`, or `trunk build`.
- Steps 7–9 also need the stress run (`niri-dash` stress subcommand, under
  `NIRI_DASH_HOME=target/stress-home`) and a real-app check via `/run`. Never touch the
  live config: always set `NIRI_DASH_HOME`.
- Commit at the end of each step. Each commit compiles and passes tests on its own.
- Work in this checkout on main, starting only once the peer session `beep-29` has
  committed its four files. Push to origin when everything is done.
