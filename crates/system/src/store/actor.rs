//! The store as an actor: [`Core`] with the files around it, written a moment after a change, and
//! watched for changes made by someone else.

use super::{Command, Core, Event, Opened, Paths};
use crate::{Receiver, Sink};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{sync::mpsc, time::Instant};

/// How long a change waits to be written, so the ones that follow it go out with it (a slider
/// being dragged, a run of arranges).
const SETTLE: Duration = Duration::from_millis(300);

/// Editors save in several steps: how long to wait for the last of them.
const BURST: Duration = Duration::from_millis(50);

/// How many changes notify may have waiting.
const SEEN: usize = 64;

pub(crate) struct Store {
    core: Core,

    paths: Paths,

    events: Sink<crate::Event>,

    /// What notify saw, from its own thread.
    seen: mpsc::Receiver<notify::Result<notify::Event>>,

    /// None if there is no watching here (inotify refused).
    watcher: Option<RecommendedWatcher>,

    /// The directories watched: those of config.kdl and of the theme's files.
    dirs: HashSet<PathBuf>,

    /// The theme's files, as told ([`Command::Watch`]).
    theme: Vec<PathBuf>,

    /// One of the theme's files changed since the dashboard was last told.
    theme_touched: bool,

    /// When to look at the files and write what there is.
    due: Option<Instant>,
}

impl Store {
    pub(crate) fn new(opened: Opened, events: Sink<crate::Event>) -> Self {
        let (tx, seen) = mpsc::channel(SEEN);
        // Notify's thread waits for room: a change is never lost, a burst only holds it up.
        let watcher = notify::recommended_watcher(move |ev| {
            let _ = tx.blocking_send(ev);
        })
        .map_err(|e| log::warn!("not watching config.kdl for changes: {e}"))
        .ok();
        let mut store = Self {
            core: opened.core,
            paths: opened.paths,
            events,
            seen,
            watcher,
            dirs: HashSet::new(),
            theme: Vec::new(),
            theme_touched: false,
            due: None,
        };
        // A config.kdl that isn't there is written right away.
        if store.core.dirty() {
            store.soon(Duration::ZERO);
        }
        store.watch();
        store
    }

    /// Take commands until every sender is gone, write what is left, and hand back the store.
    pub(crate) async fn event_loop(mut self, mut rx: Receiver<Command>) -> Self {
        loop {
            let due = self.due;
            tokio::select! {
                cmd = rx.recv() => match cmd {
                    Some(cmd) => self.command(cmd),
                    None => break,
                },
                Some(seen) = self.seen.recv() => self.saw(seen),
                () = tokio::time::sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {
                    self.due = None;
                    self.sync().await;
                }
            }
        }
        log::debug!("store: the last sender is gone");
        self.sync().await;
        self
    }

    fn command(&mut self, cmd: Command) {
        log::debug!("store: {cmd:?}");
        match cmd {
            Command::Config { rev, ops } => match self.core.change_config(rev, ops) {
                Some(refused) => self.tell(crate::Event::Toast(refused)),
                None => self.soon(SETTLE),
            },
            Command::State(op) => {
                self.core.change_state(op);
                self.soon(SETTLE);
            }
            Command::Watch(files) => {
                self.theme = files;
                self.watch();
            }
        }
    }

    /// Look at the files no later than `after` from now.
    fn soon(&mut self, after: Duration) {
        let at = Instant::now() + after;
        self.due = Some(self.due.map_or(at, |due| due.min(at)));
    }

    /// Something changed in a watched directory: config.kdl, or one of the theme's files, or
    /// neither.
    fn saw(&mut self, seen: notify::Result<notify::Event>) {
        let Ok(ev) = seen else { return };
        if ev.kind.is_access() {
            return;
        }
        let config = resolve(&self.paths.config);
        let theme: Vec<PathBuf> = self.theme.iter().map(|p| resolve(p)).collect();
        let mut any = false;
        for path in &ev.paths {
            if *path == config {
                any = true;
            }
            if theme.contains(path) {
                self.theme_touched = true;
                any = true;
            }
        }
        if any {
            self.soon(BURST);
        }
    }

    /// Read config.kdl, settle it with what the store has, write what there is, and say what
    /// changed.
    async fn sync(&mut self) {
        let disk = tokio::fs::read_to_string(&self.paths.config).await.ok();
        let synced = self.core.sync(disk);
        if let Some(text) = synced.config {
            log::debug!("store: writing config.kdl");
            write(self.paths.config.clone(), text).await;
        }
        if let Some(json) = synced.state {
            log::debug!("store: writing state.json");
            write(self.paths.state.clone(), json).await;
        }
        if let Some(ev) = synced.event {
            self.tell(ev);
        }
        if std::mem::take(&mut self.theme_touched) {
            self.tell(Event::ThemeFiles);
        }
        // A symlinked file may point somewhere else now.
        self.watch();
    }

    fn tell(&self, ev: impl Into<crate::Event>) {
        let _ = self.events.send(ev.into());
    }

    /// Watch the directories that hold config.kdl and the theme's files (after following
    /// symlinks, so a symlinked dotfile counts as its target), and no others.
    fn watch(&mut self) {
        let Some(watcher) = &mut self.watcher else {
            return;
        };
        let want: HashSet<PathBuf> = std::iter::once(&self.paths.config)
            .chain(&self.theme)
            .filter_map(|p| resolve(p).parent().map(Path::to_path_buf))
            .collect();
        for dir in self.dirs.difference(&want) {
            let _ = watcher.unwatch(dir);
        }
        for dir in want.difference(&self.dirs) {
            if let Err(e) = watcher.watch(dir, RecursiveMode::NonRecursive) {
                log::debug!("watching {}: {e}", dir.display());
            }
        }
        self.dirs = want;
    }
}

/// The file `path` stands for: its target if it is a symlink, or, if it isn't there (yet), the
/// same name in its directory's target.
fn resolve(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        match (
            path.parent().and_then(|d| std::fs::canonicalize(d).ok()),
            path.file_name(),
        ) {
            (Some(dir), Some(name)) => dir.join(name),
            _ => path.to_path_buf(),
        }
    })
}

/// Write `path` through a temporary file, off the loop. A write that fails is logged.
async fn write(path: PathBuf, text: String) {
    let shown = path.display().to_string();
    match tokio::task::spawn_blocking(move || crate::paths::write(&path, &text)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => log::warn!("writing {shown}: {e}"),
        Err(e) => log::warn!("writing {shown}: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Op, Rect, Shape, StateOp, WidgetId};

    const TEXT: &str = "layout {\n    clock col=0 row=0 width=4 height=2\n}\n";

    /// A store on files in a directory of their own.
    fn store(dir: &Path, config: Option<&str>) -> (Store, std::sync::mpsc::Receiver<crate::Event>) {
        let paths = Paths {
            config: dir.join("config.kdl"),
            state: dir.join("state.json"),
        };
        if let Some(text) = config {
            std::fs::write(&paths.config, text).unwrap();
        }
        let (opened, _) = crate::store::open(paths, TEXT);
        let (events, rx) = crate::Sink::channel();
        (Store::new(opened, events), rx)
    }

    fn tempdir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("niri-dash-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn what_it_was_told_is_on_disk_once_it_ends() {
        let dir = tempdir("ends");
        let (store, _events) = store(&dir, Some(TEXT));
        let (tx, rx) = crate::channel(8);
        tx.send(Command::Config {
            rev: Default::default(),
            ops: vec![Op::Place {
                id: WidgetId(1),
                at: Rect {
                    col: 6,
                    row: 0,
                    w: 4,
                    h: 2,
                },
                shape: Shape::Rect,
                default_shape: Shape::Rect,
            }],
        })
        .await
        .unwrap();
        tx.send(Command::State(StateOp::Dnd(Some(3))))
            .await
            .unwrap();
        drop(tx);
        store.event_loop(rx).await;
        let config = std::fs::read_to_string(dir.join("config.kdl")).unwrap();
        assert!(config.contains("col=6"), "{config}");
        let state = std::fs::read_to_string(dir.join("state.json")).unwrap();
        assert!(state.contains("\"dnd_until\": 3"), "{state}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_system_that_stops_has_written_what_its_store_had() {
        let dir = tempdir("stops");
        let paths = Paths {
            config: dir.join("config.kdl"),
            state: dir.join("state.json"),
        };
        let (opened, _) = crate::store::open(paths, TEXT);
        let (events, _rx) = crate::Sink::channel();
        let crate::System {
            commands, stopped, ..
        } = crate::mock(events, Some(opened)).unwrap();
        commands
            .send(crate::Command::Store(Command::State(StateOp::Dnd(Some(5)))))
            .unwrap();
        drop(commands);
        assert!(stopped.wait(Duration::from_secs(5)), "it stops");
        let state = std::fs::read_to_string(dir.join("state.json")).unwrap();
        assert!(state.contains("\"dnd_until\": 5"), "{state}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_missing_config_is_written() {
        let dir = tempdir("missing");
        let (store, _events) = store(&dir, None);
        let (tx, rx) = crate::channel(8);
        drop(tx);
        store.event_loop(rx).await;
        assert_eq!(
            std::fs::read_to_string(dir.join("config.kdl")).unwrap(),
            TEXT
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn an_edit_made_meanwhile_is_kept_and_reported() {
        let dir = tempdir("edited");
        let (store, events) = store(&dir, Some(TEXT));
        let theirs = TEXT.replace("col=0", "col=2");
        std::fs::write(dir.join("config.kdl"), &theirs).unwrap();
        let (tx, rx) = crate::channel(8);
        tx.send(Command::Config {
            rev: Default::default(),
            ops: vec![Op::Pin {
                id: WidgetId(1),
                pinned: true,
            }],
        })
        .await
        .unwrap();
        drop(tx);
        store.event_loop(rx).await;
        assert_eq!(
            std::fs::read_to_string(dir.join("config.kdl")).unwrap(),
            theirs
        );
        assert!(matches!(
            events.try_recv(),
            Ok(crate::Event::Store(Event::Config(_)))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
