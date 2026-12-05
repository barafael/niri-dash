//! Windows and workspaces from niri's event stream; window actions over the IPC socket.

use super::icons::Icons;
use super::{Ctx, Dedup, IconSrc, keyboard, strip_spinner};
pub use crate::privacy::ScreenCast;
pub use crate::windows::{Row, State as WindowsState};
use niri_ipc::state::{EventStreamState, EventStreamStatePart};
use niri_ipc::{Action, Reply, Request, Response, socket::Socket};
use std::time::Duration;

/// Talking to niri over its IPC socket failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("connecting to niri: {0}")]
    Connect(#[source] std::io::Error),
    #[error("talking to niri: {0}")]
    Io(#[from] std::io::Error),
    /// niri understood the request and refused it.
    #[error("niri: {0}")]
    Refused(String),
    #[error("niri sent an unexpected reply")]
    Unexpected,
    #[error("background task failed: {0}")]
    Task(#[from] tokio::task::JoinError),
}

pub fn request(req: Request) -> Result<Response, Error> {
    let mut socket = Socket::connect().map_err(Error::Connect)?;
    let reply: Reply = socket.send(req)?;
    reply.map_err(Error::Refused)
}

/// Run an action on a blocking thread (the socket is synchronous).
pub async fn action_async(a: Action) -> Result<(), Error> {
    tokio::task::spawn_blocking(move || action(a)).await?
}

pub fn action(a: Action) -> Result<(), Error> {
    request(Request::Action(a)).map(|_| ())
}

fn build(state: &EventStreamState, icons: &mut Icons) -> WindowsState {
    let mut workspaces: Vec<_> = state.workspaces.workspaces.values().collect();
    workspaces.sort_by(|a, b| a.output.cmp(&b.output).then(a.idx.cmp(&b.idx)));
    let multi_output = {
        let mut outs: Vec<_> = workspaces
            .iter()
            .filter_map(|w| w.output.as_deref())
            .collect();
        outs.dedup();
        outs.len() > 1
    };
    let mut rows = Vec::new();
    let mut count = 0;
    let mut focused = None;
    for ws in workspaces {
        let mut wins: Vec<_> = state
            .windows
            .windows
            .values()
            .filter(|w| w.workspace_id == Some(ws.id))
            .collect();
        if wins.is_empty() {
            continue;
        }
        wins.sort_by_key(|w| {
            (
                w.is_floating,
                w.layout
                    .pos_in_scrolling_layout
                    .unwrap_or((usize::MAX, usize::MAX)),
                w.id,
            )
        });
        let mut title = format!("Workspace {}", ws.idx);
        if let Some(name) = &ws.name {
            title.push_str(&format!(" · {name}"));
        }
        if multi_output && let Some(o) = &ws.output {
            title.push_str(&format!(" · {o}"));
        }
        if ws.is_focused {
            title.push_str("  (current)");
        }
        rows.push(Row {
            id: 0,
            header: true,
            title,
            app: String::new(),
            icon: IconSrc::None,
            focused: false,
            urgent: false,
        });
        for w in wins {
            count += 1;
            let app = w.app_id.clone().unwrap_or_default();
            let icon = icons
                .app_icon(&app)
                .map(IconSrc::Path)
                .unwrap_or(IconSrc::None);
            if w.is_focused {
                focused = Some(icon.clone());
            }
            rows.push(Row {
                id: w.id,
                header: false,
                title: w
                    .title
                    .as_deref()
                    .map(strip_spinner)
                    .filter(|t| !t.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| app.clone()),
                app: app.rsplit('.').next().unwrap_or(&app).to_string(),
                icon,
                focused: w.is_focused,
                urgent: w.is_urgent,
            });
        }
    }
    WindowsState {
        connected: true,
        rows,
        count,
        focused_icon: focused,
    }
}

/// What the event stream last sent, kept across reconnects.
#[derive(Default)]
struct Sent {
    windows: Dedup<WindowsState>,
    layouts: Dedup<Option<keyboard::Layouts>>,
    casts: Dedup<Vec<ScreenCast>>,
    /// The name of the output with the focus, when its size was last looked up.
    output_name: Option<String>,
    output: Dedup<Option<crate::host::Output>>,
}

impl Sent {
    fn windows(&mut self, ctx: &Ctx, windows: WindowsState) {
        if self.windows.changed(&windows) {
            ctx.send(crate::windows::Event::State(windows));
        }
    }
}

pub fn start(ctx: Ctx) {
    if ctx.dormant {
        return;
    }
    std::thread::Builder::new()
        .name("niri-events".into())
        .spawn(move || {
            let mut sent = Sent::default();
            let mut icons = Icons::default();
            let rules = keyboard::Rules::load();
            let mut warned = false;
            loop {
                // Warn once; niri may simply not be running (yet).
                if let Err(e) = stream(&ctx, &mut sent, &mut icons, &rules) {
                    if warned {
                        log::debug!("niri event stream: {e}");
                    } else {
                        log::warn!("niri event stream: {e}");
                        warned = true;
                    }
                } else {
                    warned = false;
                }
                sent.windows(&ctx, WindowsState::default());
                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .expect("spawning niri thread");
}

fn stream(
    ctx: &Ctx,
    sent: &mut Sent,
    icons: &mut Icons,
    rules: &keyboard::Rules,
) -> Result<(), Error> {
    let mut socket = Socket::connect().map_err(Error::Connect)?;
    let reply = socket.send(Request::EventStream)?;
    reply.map_err(Error::Refused)?;
    let mut read = socket.read_events();
    let mut state = EventStreamState::default();
    loop {
        let ev = read()?;
        let config_changed = matches!(ev, niri_ipc::Event::ConfigLoaded { .. });
        state.apply(ev);
        sent.windows(ctx, build(&state, icons));
        let layouts = state.keyboard_layouts.keyboard_layouts.as_ref().map(|l| {
            let names = l.names.iter().map(String::as_str);
            keyboard::Layouts::from_names(names, l.current_idx.into(), rules)
        });
        if sent.layouts.changed(&layouts) {
            ctx.send(crate::keyboard::Event::Layouts(layouts));
        }
        let casts = casts(&state);
        if sent.casts.changed(&casts) {
            ctx.send(crate::privacy::Event::Casts(casts));
        }
        // Where the dashboard would appear: looked up again when the focus moves to another
        // output and when the config (which sets sizes and scales) is reloaded. A scale changed
        // only by `niri msg output` shows with the next of those; the surface takes the right
        // one from the compositor anyway, a frame later.
        if let Some(name) = focused_output_name(&state)
            && (config_changed || sent.output_name.as_ref() != Some(&name))
        {
            sent.output_name = Some(name);
            let output = focused_output();
            if sent.output.changed(&output) {
                ctx.send(crate::host::Event::Output(output));
            }
        }
        if config_changed {
            ctx.refresh();
        }
    }
}

/// The name of the output whose workspace has the focus.
fn focused_output_name(state: &EventStreamState) -> Option<String> {
    let ws = state
        .workspaces
        .workspaces
        .values()
        .find(|w| w.is_focused)?;
    ws.output.clone()
}

/// The size and scale of the output with the focus, if niri says. Blocks (the socket is
/// synchronous).
pub fn focused_output() -> Option<crate::host::Output> {
    match request(Request::FocusedOutput) {
        Ok(Response::FocusedOutput(Some(out))) => {
            let l = out.logical?;
            Some(crate::host::Output {
                width: l.width,
                height: l.height,
                scale: l.scale,
            })
        }
        _ => None,
    }
}

fn casts(state: &EventStreamState) -> Vec<ScreenCast> {
    let mut v: Vec<ScreenCast> = state
        .casts
        .casts
        .values()
        .map(|c| ScreenCast {
            session_id: c.session_id,
            target: match &c.target {
                niri_ipc::CastTarget::Nothing {} => "nothing yet".into(),
                niri_ipc::CastTarget::Output { name } => format!("screen {name}"),
                niri_ipc::CastTarget::Window { id } => state
                    .windows
                    .windows
                    .get(id)
                    .and_then(|w| w.title.clone())
                    .map_or_else(
                        || "a window".into(),
                        |t| format!("window \u{201c}{t}\u{201d}"),
                    ),
            },
            active: c.is_active,
            pid: c.pid,
            process: c
                .pid
                .and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).ok())
                .map(|s| s.trim().to_string()),
            pw_node: c.pw_node_id,
        })
        .collect();
    v.sort_by_key(|c| c.session_id);
    v
}

pub fn switch_layout(ctx: &Ctx, to: keyboard::Switch) {
    use niri_ipc::LayoutSwitchTarget as T;
    let layout = match to {
        keyboard::Switch::Next => T::Next,
        keyboard::Switch::Prev => T::Prev,
        keyboard::Switch::Index(i) => T::Index(i.min(255) as u8),
    };
    ctx.act("Switch layout", async move {
        action_async(Action::SwitchLayout { layout }).await
    });
}

pub fn stop_cast(ctx: &Ctx, session_id: u64) {
    ctx.act("Stop screen sharing", async move {
        action_async(Action::StopCast { session_id }).await
    });
}

/// Let the user click a pixel anywhere; `None` if they cancelled. Blocks until then.
pub fn pick_color() -> Result<Option<[f64; 3]>, Error> {
    match request(Request::PickColor)? {
        Response::PickedColor(c) => Ok(c.map(|c| c.rgb)),
        other => {
            log::debug!("pick color: unexpected reply {other:?}");
            Err(Error::Unexpected)
        }
    }
}

pub fn focus(ctx: &Ctx, id: u64) {
    ctx.act("Focus window", async move {
        action_async(Action::FocusWindow { id }).await
    });
}

/// Focus the window of process `pid`, if it has one.
pub fn focus_pid(ctx: &Ctx, pid: i32) {
    ctx.act("Focus window", async move {
        tokio::task::spawn_blocking(move || {
            let Response::Windows(windows) = request(Request::Windows)? else {
                return Ok(());
            };
            match windows.iter().find(|w| w.pid == Some(pid)) {
                Some(w) => action(Action::FocusWindow { id: w.id }),
                None => Ok(()),
            }
        })
        .await?
    });
}

pub fn close(ctx: &Ctx, id: u64) {
    ctx.act("Close window", async move {
        action_async(Action::CloseWindow { id: Some(id) }).await
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use niri_ipc::{Event, Workspace};

    fn workspace(id: u64, output: &str, focused: bool) -> Workspace {
        Workspace {
            id,
            idx: 1,
            name: None,
            output: Some(output.into()),
            is_urgent: false,
            is_active: true,
            is_focused: focused,
            active_window_id: None,
        }
    }

    /// The output with the focus is the one whose workspace has it, and it follows the focus.
    #[test]
    fn the_focused_output_follows_the_focus() {
        let mut state = EventStreamState::default();
        assert_eq!(focused_output_name(&state), None);
        state.apply(Event::WorkspacesChanged {
            workspaces: vec![workspace(1, "eDP-1", true), workspace(2, "DP-2", false)],
        });
        assert_eq!(focused_output_name(&state).as_deref(), Some("eDP-1"));
        state.apply(Event::WorkspaceActivated {
            id: 2,
            focused: true,
        });
        assert_eq!(focused_output_name(&state).as_deref(), Some("DP-2"));
    }
}
