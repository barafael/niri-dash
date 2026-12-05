//! The store in a browser: the same [`Core`], with the page's localStorage for its files (see
//! [`crate::paths`]). Writing there takes no time, so it writes right away. Another tab that
//! changes config.kdl is heard through the page's `storage` event, as the desktop hears an editor
//! through inotify, and its version wins the same way.

use super::{Command, Core, Opened, Paths};
use crate::{Receiver, Sink};
use wasm_bindgen::{JsCast, closure::Closure};

/// Run the store until every sender is gone.
pub(crate) async fn run(opened: Opened, events: Sink<crate::Event>, mut rx: Receiver<Command>) {
    let Opened { mut core, paths } = opened;
    let (tx, mut changed) = tokio::sync::mpsc::channel::<()>(1);
    // Only other tabs' changes come as events; a full queue means one is waiting already.
    let heard = Closure::<dyn FnMut(web_sys::StorageEvent)>::new(move |_| {
        let _ = tx.try_send(());
    });
    let window = web_sys::window();
    if let Some(w) = &window {
        let _ = w.add_event_listener_with_callback("storage", heard.as_ref().unchecked_ref());
    }
    sync(&mut core, &paths, &events);
    loop {
        tokio::select! {
            cmd = rx.recv() => match cmd {
                Some(Command::Config { rev, ops }) => {
                    if let Some(refused) = core.change_config(rev, ops) {
                        let _ = events.send(crate::Event::Toast(refused));
                    }
                }
                Some(Command::State(op)) => core.change_state(op),
                // A page's theme files change only with it.
                Some(Command::Watch(_)) => continue,
                None => break,
            },
            Some(()) = changed.recv() => {}
        }
        sync(&mut core, &paths, &events);
    }
    if let Some(w) = &window {
        let _ = w.remove_event_listener_with_callback("storage", heard.as_ref().unchecked_ref());
    }
}

/// Settle what the store has with what the page keeps, write what there is, and say what changed.
fn sync(core: &mut Core, paths: &Paths, events: &Sink<crate::Event>) {
    let synced = core.sync(crate::paths::read(&paths.config));
    for (path, text) in [(&paths.config, synced.config), (&paths.state, synced.state)] {
        if let Some(text) = text
            && let Err(e) = crate::paths::write(path, &text)
        {
            log::warn!("keeping {}: {e}", path.display());
        }
    }
    if let Some(ev) = synced.event {
        let _ = events.send(crate::Event::Store(ev));
    }
}
