//! `niri-dash say`: the mascots' own command, so the app's side of the line. It names the
//! mascot widget's kind for the standalone app's socket.

use super::{Error, Result, named_socket_path, send, socket_path};
use crate::tiles::Kind;
use crate::{Control, mascots};

/// `niri-dash say`: hand a line to the dashboard and to a standalone mascot app, if running.
pub(super) fn say(
    text: Vec<String>,
    to: Option<String>,
    outfit: Option<mascots::Outfit>,
    secs: Option<u64>,
    show: bool,
) -> Result<()> {
    let text = if text == ["-"] {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).map_err(Error::Stdin)?;
        s
    } else {
        text.join(" ")
    };
    let say = mascots::Say {
        text: mascots::clean(&text),
        to,
        outfit,
        secs,
    };
    if say.text.is_empty() {
        return Err(Error::NothingToSay);
    }
    say.target().map_err(Error::BadTarget)?;
    let wire = say.to_wire();
    let dash = send(&socket_path(), &wire).is_ok();
    let app = send(&named_socket_path(Kind::Mascot.name()), &wire).is_ok();
    if !dash && !app {
        return Err(Error::NobodyListening);
    }
    if show && dash {
        // The line is delivered either way.
        let _ = send(&socket_path(), Control::Show.as_ref());
    }
    Ok(())
}
