//! KDE's own compositor, without a screen, for the tests that need a real display: `orca.rs`
//! (Orca dies without one) and `restart.rs` (the dashboard as a daemon on it). They run in the
//! test box only.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A process that is stopped whatever happens to the test.
pub struct Running(pub Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The compositor's Wayland socket, in `$XDG_RUNTIME_DIR`.
pub const DISPLAY: &str = "niri-dash-test";

/// KWin with a virtual screen, its log in `dir/kwin.log`, once its socket is there.
pub fn compositor(dir: &Path) -> Running {
    let runtime = std::env::var("XDG_RUNTIME_DIR").expect("a runtime directory");
    let kwin = Command::new("kwin_wayland")
        .args([
            "--virtual",
            "--no-lockscreen",
            "--no-global-shortcuts",
            "--no-kactivities",
            "--socket",
            DISPLAY,
        ])
        .env("KWIN_COMPOSE", "Q")
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(dir.join("kwin.log")).expect("a file for KWin's log"))
        .spawn()
        .expect("starting KWin");
    let mut kwin = Running(kwin);
    let socket = Path::new(&runtime).join(DISPLAY);
    let start = Instant::now();
    while !socket.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(30) && kwin.0.try_wait().ok().flatten().is_none(),
            "KWin didn't come up: {}",
            std::fs::read_to_string(dir.join("kwin.log")).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    kwin
}
