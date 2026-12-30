//! The dashboard started and stopped over and over, as a user, a shortcut or a login script does:
//! the real program as a daemon on a real compositor (KWin, without a screen), on the mock
//! system's data. Each scenario counts what went wrong, and says how long a daemon took to come
//! up and to go.
//!
//! A daemon is told apart from the others by its own log: "control socket" is written once it
//! listens, and "already running" when it found another one listening.
//!
//! It starts KWin, so it runs in the test box only (`cargo testbox test restart`), where the
//! `niri-dash` program is staged beside it; anywhere else it says so and passes. The argument, if
//! any, picks the scenarios with it in their name.

#[allow(dead_code)]
mod bus;
#[path = "../testbox/inside.rs"]
mod inside;
mod kwin;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Restarts per scenario that restarts one daemon.
const RESTARTS: usize = 100;

/// How often, and how many daemons at a time, the scenario that starts several at once does.
const TOGETHER: (usize, usize) = (40, 4);

/// Restarts after a daemon was killed.
const KILLS: usize = 20;

/// Longer than a daemon takes to come up or to go, by far.
const PATIENCE: Duration = Duration::from_secs(20);

fn main() {
    if !inside::inside() {
        inside::skipped("restart");
        return;
    }
    if niri_dash_system::env::Var::PrivateBus.is_set() {
        return inner();
    }
    if !bus::rerun_privately("restart") {
        std::process::exit(1);
    }
}

/// The `niri-dash` program, staged beside this one.
fn program() -> PathBuf {
    let exe = std::env::current_exe().expect("this program's path");
    exe.with_file_name("niri-dash")
}

/// Where the daemons' logs go.
fn logs() -> PathBuf {
    std::env::temp_dir().join("restart-logs")
}

/// `niri-dash` with `args`, on the test's display, on made-up data, its log in `log`.
fn niri_dash(args: &[&str], log: &Path) -> Command {
    let mut cmd = Command::new(program());
    cmd.args(args)
        .env("WAYLAND_DISPLAY", kwin::DISPLAY)
        .env(niri_dash_system::env::Var::Mock.name(), "1")
        .env("XDG_CURRENT_DESKTOP", "KDE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(log).expect("a file for the log"));
    cmd
}

/// How a daemon is doing, by its log and its process.
#[derive(Debug, PartialEq)]
enum Is {
    Starting,
    Up,
    /// Exited, saying it found another one.
    AlreadyRunning,
    /// Exited otherwise, with what it said.
    Gone(String),
}

struct Daemon {
    child: Child,
    log: PathBuf,
    spawned: Instant,
}

impl Daemon {
    /// `niri-dash <how>` (`daemon`, or `toggle`, which becomes one).
    fn spawn(how: &str, n: usize) -> Self {
        let log = logs().join(format!("{n}-{how}.log"));
        let child = niri_dash(&[how], &log).spawn().expect("starting niri-dash");
        Self {
            child,
            log,
            spawned: Instant::now(),
        }
    }

    fn said(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    fn is(&mut self) -> Is {
        let exited = self.child.try_wait().expect("asking about the daemon");
        let said = self.said();
        match exited {
            None if said.contains("control socket") => Is::Up,
            None => Is::Starting,
            Some(_) if said.contains("already running") => Is::AlreadyRunning,
            Some(status) => Is::Gone(format!("{status}: {said}")),
        }
    }

    /// Until it is up or gone: what it is, and how long it took from its start.
    fn settle(&mut self) -> (Is, Duration) {
        loop {
            match self.is() {
                Is::Starting if self.spawned.elapsed() < PATIENCE => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Is::Starting => panic!("a daemon didn't come up:\n{}", self.said()),
                is => return (is, self.spawned.elapsed()),
            }
        }
    }

    /// Until its process is gone: how long that took from `since`, or None if it didn't.
    fn exited(&mut self, since: Instant, within: Duration) -> Option<Duration> {
        while since.elapsed() < within {
            if self
                .child
                .try_wait()
                .expect("asking about the daemon")
                .is_some()
            {
                return Some(since.elapsed());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        None
    }

    fn alive(&mut self) -> bool {
        self.child
            .try_wait()
            .expect("asking about the daemon")
            .is_none()
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `niri-dash quit`, as a user types it: it returns once the request is sent.
fn quit() {
    let log = logs().join("quit.log");
    let status = niri_dash(&["quit"], &log)
        .status()
        .expect("running niri-dash quit");
    assert!(status.success(), "niri-dash quit: {status}");
}

/// Times, for saying how they spread.
#[derive(Default)]
struct Times(Vec<Duration>);

impl Times {
    fn add(&mut self, d: Duration) {
        self.0.push(d);
    }
}

impl std::fmt::Display for Times {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mut v = self.0.clone();
        if v.is_empty() {
            return write!(f, "none");
        }
        v.sort();
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        write!(
            f,
            "median {:.0} ms, 90% {:.0} ms, max {:.0} ms",
            ms(v[v.len() / 2]),
            ms(v[v.len() * 9 / 10]),
            ms(v[v.len() - 1])
        )
    }
}

/// What a scenario found: the counts of what went wrong, and the times it saw.
#[derive(Default)]
struct Found {
    problems: Vec<String>,
    up: Times,
    gone: Times,
}

impl Found {
    fn problem(&mut self, what: impl Into<String>) {
        let what = what.into();
        if self.problems.len() < 10 {
            println!("    {what}");
        }
        self.problems.push(what);
    }
}

/// A daemon that is up, started with `daemon`.
fn first(n: usize, found: &mut Found) -> Daemon {
    let mut d = Daemon::spawn("daemon", n);
    match d.settle() {
        (Is::Up, t) => found.up.add(t),
        other => panic!("the first daemon didn't come up: {other:?}"),
    }
    d
}

/// `RESTARTS` times: `niri-dash quit`, then `how` (`daemon` or `toggle`), right away or once the
/// one before has exited (`wait`). The new one must come up, and the old one go.
fn restarts(how: &str, wait: bool) -> Found {
    let mut found = Found::default();
    let mut current = first(0, &mut found);
    for n in 1..=RESTARTS {
        let asked = Instant::now();
        quit();
        if wait {
            match current.exited(asked, PATIENCE) {
                Some(t) => found.gone.add(t),
                None => panic!("a daemon didn't quit"),
            }
        }
        let mut next = Daemon::spawn(how, n);
        let (is, t) = next.settle();
        if !wait {
            match current.exited(asked, PATIENCE) {
                Some(t) => found.gone.add(t),
                None => found.problem(format!("{n}: the old daemon is still running")),
            }
        }
        match is {
            Is::Up => found.up.add(t),
            Is::AlreadyRunning => {
                found.problem(format!(
                    "{n}: `{how}` found the old one still listening, {:.0} ms after the quit",
                    t.as_secs_f64() * 1000.0
                ));
                // Go on from a daemon that is up.
                next = first(1000 + n, &mut found);
            }
            // `toggle` that found the old one handed it the toggle, and nothing is left running.
            Is::Gone(why) => {
                found.problem(format!("{n}: `{how}` didn't become the daemon: {why}"));
                next = first(1000 + n, &mut found);
            }
            Is::Starting => unreachable!("settled"),
        }
        current = next;
    }
    quit();
    let _ = current.exited(Instant::now(), PATIENCE);
    found
}

/// Several daemons started at once: one comes up, the others say another is running, and the
/// one up is the one a quit reaches (none is left over, listening on a socket no one can find).
fn together() -> Found {
    let mut found = Found::default();
    let (times, k) = TOGETHER;
    for n in 1..=times {
        let mut ds: Vec<Daemon> = (0..k)
            .map(|i| Daemon::spawn("daemon", n * 10 + i))
            .collect();
        let mut up = 0;
        for d in &mut ds {
            match d.settle() {
                (Is::Up, t) => {
                    up += 1;
                    found.up.add(t);
                }
                (Is::AlreadyRunning, _) => {}
                (other, _) => found.problem(format!("{n}: {other:?}")),
            }
        }
        if up != 1 {
            found.problem(format!("{n}: {up} of {k} came up"));
        }
        let asked = Instant::now();
        quit();
        for d in &mut ds {
            if d.alive() && d.exited(asked, Duration::from_secs(3)).is_none() {
                found.problem(format!(
                    "{n}: a daemon a quit doesn't reach is still running"
                ));
            }
        }
    }
    found
}

/// A daemon killed, which leaves its socket file behind: the next one must come up all the same.
fn after_a_kill() -> Found {
    let mut found = Found::default();
    let socket = std::env::var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .expect("a runtime directory")
        .join(format!("niri-dash-{}.sock", kwin::DISPLAY));
    let mut current = first(0, &mut found);
    for n in 1..=KILLS {
        let _ = current.child.kill();
        let _ = current.child.wait();
        if !socket.exists() {
            found.problem(format!(
                "{n}: no socket file left behind ({})",
                socket.display()
            ));
        }
        let mut next = Daemon::spawn("daemon", n);
        match next.settle() {
            (Is::Up, t) => found.up.add(t),
            (other, _) => found.problem(format!("{n}: after a kill: {other:?}")),
        }
        current = next;
    }
    quit();
    let _ = current.exited(Instant::now(), PATIENCE);
    found
}

/// A scenario: its name, and what runs it.
type Scenario = (&'static str, fn() -> Found);

fn inner() {
    let filter = std::env::args().skip(1).find(|a| !a.starts_with('-'));
    let _ = std::fs::remove_dir_all(logs());
    std::fs::create_dir_all(logs()).expect("a directory for the logs");
    assert!(program().exists(), "no niri-dash beside this program");
    let _kwin = kwin::compositor(&std::env::temp_dir());

    let scenarios: [Scenario; 5] = [
        ("quit_then_daemon", || restarts("daemon", false)),
        ("quit_wait_then_daemon", || restarts("daemon", true)),
        ("quit_then_toggle", || restarts("toggle", false)),
        ("several_at_once", together),
        ("after_a_kill", after_a_kill),
    ];
    let (mut passed, mut failed) = (0, Vec::new());
    for (name, scenario) in scenarios {
        if filter.as_ref().is_some_and(|f| !name.contains(f.as_str())) {
            continue;
        }
        println!("test restart::{name} ...");
        let found = scenario();
        println!("    up:   {}", found.up);
        println!("    gone: {}", found.gone);
        if found.problems.is_empty() {
            println!("test restart::{name} ... ok");
            passed += 1;
        } else {
            println!(
                "test restart::{name} ... FAILED ({} problems)",
                found.problems.len()
            );
            failed.push(name);
        }
    }
    println!();
    if failed.is_empty() {
        println!("test result: ok. {passed} passed; 0 failed");
    } else {
        println!(
            "test result: FAILED. {passed} passed; {} failed: {}",
            failed.len(),
            failed.join(", ")
        );
        std::process::exit(1);
    }
}
