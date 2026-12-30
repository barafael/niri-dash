//! The store's decisions, without the files: what to write, and what to tell the dashboard, given
//! what is on disk. The actor around it reads and writes ([`super::actor`]); tests and the mock
//! system use it as it is.

use super::{
    CONFIG_VERSION, Config, ConfigFile, Event, Op, Rev, STATE_VERSION, Saved, State, StateOp,
    SyntaxError,
    doc::{parse_doc, version_of},
    state::OnDisk,
};

/// config.kdl and state.json, as the store has them.
#[derive(Debug)]
pub struct Core {
    /// config.kdl, or why it doesn't parse.
    file: Result<ConfigFile, SyntaxError>,

    rev: Rev,

    /// config.kdl as it was last read or written: what is on disk, unless someone else changed
    /// it since. None while there is no file.
    known: Option<String>,

    /// config.kdl has changes that aren't on disk yet.
    config_dirty: bool,

    /// config.kdl's version, if it is newer than this niri-dash's: it is read as well as it can
    /// be, and not written over.
    newer: Option<u32>,

    state: State,

    /// state.json has changes that aren't on disk yet.
    state_dirty: bool,

    /// state.json is newer than this niri-dash's: it is read, and not written over.
    state_newer: bool,
}

/// config.kdl's version, if it is newer than [`CONFIG_VERSION`].
fn newer(file: &Result<ConfigFile, SyntaxError>) -> Option<u32> {
    let version = version_of(file.as_ref().ok()?.doc()).ok()?;
    (version > CONFIG_VERSION).then_some(version)
}

/// What a [`Core::sync`] leaves to do.
#[derive(Debug, Default)]
pub struct Synced {
    /// Write config.kdl with this.
    pub config: Option<String>,

    /// Write state.json with this.
    pub state: Option<String>,

    /// Tell the dashboard this.
    pub event: Option<Event>,
}

impl Core {
    /// The store with config.kdl and state.json as they are on disk (None for a file that isn't
    /// there), and what the dashboard starts from. `default` stands in for a missing config.kdl,
    /// and is written by the first [`Core::sync`]; a missing or broken state.json starts fresh.
    pub fn open(config: Option<String>, state: Option<String>, default: &str) -> (Self, Saved) {
        let file = parse_doc(config.as_deref().unwrap_or(default)).map(ConfigFile::open);
        let state = state.and_then(|text| {
            serde_json::from_str::<OnDisk<State>>(&text)
                .map_err(|e| log::warn!("state.json: {e}; starting fresh"))
                .ok()
        });
        let state_newer = state.as_ref().is_some_and(|s| s.version > STATE_VERSION);
        if let Some(s) = state.as_ref().filter(|_| state_newer) {
            log::warn!(
                "state.json is version {}, from a newer niri-dash (this one writes {STATE_VERSION}): \
                 it is read, and not written over",
                s.version
            );
        }
        let state = state.map(|s| s.state).unwrap_or_default();
        let core = Self {
            config_dirty: config.is_none() && file.is_ok(),
            known: config,
            rev: Rev::default(),
            newer: newer(&file),
            file,
            state: State::clone(&state),
            state_dirty: false,
            state_newer,
        };
        let saved = Saved {
            config: core.config(),
            state,
        };
        (core, saved)
    }

    /// config.kdl as the store has it, or why it doesn't parse.
    pub fn config(&self) -> Result<Config, SyntaxError> {
        self.file.clone().map(|file| Config {
            rev: self.rev,
            file,
        })
    }

    /// config.kdl's text as the store has it, written or not.
    pub fn config_text(&self) -> Option<String> {
        self.file.as_ref().ok().map(ConfigFile::text)
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Changes to config.kdl, made on version `rev` of it. While it doesn't parse they aren't
    /// made: the answer is what to tell the user.
    pub fn change_config(&mut self, rev: Rev, ops: Vec<Op>) -> Option<String> {
        match &mut self.file {
            Err(_) => {
                Some("config.kdl has errors, so edits aren't saved. Fix the file first.".into())
            }
            Ok(_) if let Some(version) = self.newer => Some(format!(
                "config.kdl is version {version}, from a newer niri-dash, so edits aren't saved."
            )),
            Ok(_) if rev != self.rev => {
                log::debug!("dropped changes to a config.kdl that was read again since");
                None
            }
            Ok(file) => {
                file.apply(ops);
                self.config_dirty = true;
                None
            }
        }
    }

    pub fn change_state(&mut self, op: StateOp) {
        self.state_dirty |= self.state.apply(op);
    }

    /// Whether there is anything to write.
    pub fn dirty(&self) -> bool {
        self.config_dirty || self.state_dirty
    }

    /// Look at config.kdl as it is on disk now (`disk`; None if it isn't there): if someone else
    /// changed it, their version wins, and the changes not written yet are dropped. Then what to
    /// write, and to tell. A file someone removed is written again with the next change.
    pub fn sync(&mut self, disk: Option<String>) -> Synced {
        let mut synced = Synced::default();
        match disk {
            Some(text) if self.known.as_ref() != Some(&text) => {
                self.config_dirty = false;
                self.rev = Rev(self.rev.0 + 1);
                synced.event = Some(match parse_doc(&text) {
                    Ok(doc) => {
                        match &mut self.file {
                            Ok(file) => file.reload(doc),
                            Err(_) => self.file = Ok(ConfigFile::open(doc)),
                        }
                        Event::Config(Box::new(self.config().expect("it parsed")))
                    }
                    Err(e) => {
                        self.file = Err(e.clone());
                        Event::Broken(e)
                    }
                });
                self.newer = newer(&self.file);
                self.known = Some(text);
            }
            Some(_) => {}
            None => self.known = None,
        }
        if self.config_dirty
            && let Some(text) = self.config_text()
        {
            self.known = Some(text.clone());
            synced.config = Some(text);
        }
        self.config_dirty = false;
        if std::mem::take(&mut self.state_dirty) && !self.state_newer {
            let disk = OnDisk {
                version: STATE_VERSION,
                state: &self.state,
            };
            synced.state = Some(serde_json::to_string_pretty(&disk).expect("the state serializes"));
        }
        synced
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Rect, Shape, Widget, WidgetId};

    const TEXT: &str = "layout {\n    clock col=0 row=0 width=4 height=2\n}\n";

    fn place(col: i32) -> Op {
        Op::Place {
            id: WidgetId(1),
            at: Rect {
                col,
                row: 0,
                w: 4,
                h: 2,
            },
            shape: Shape::Rect,
            default_shape: Shape::Rect,
        }
    }

    #[test]
    fn a_missing_config_is_written_from_the_default() {
        let (mut core, saved) = Core::open(None, None, TEXT);
        assert!(saved.config.is_ok());
        let synced = core.sync(None);
        assert_eq!(synced.config.as_deref(), Some(TEXT));
        assert!(synced.event.is_none());
        assert!(
            core.sync(Some(TEXT.into())).config.is_none(),
            "our own write"
        );
    }

    #[test]
    fn changes_are_written_once() {
        let (mut core, _) = Core::open(Some(TEXT.into()), None, "");
        assert_eq!(core.change_config(Rev::default(), vec![place(5)]), None);
        core.change_state(StateOp::Dnd(Some(1)));
        let synced = core.sync(Some(TEXT.into()));
        assert!(synced.config.unwrap().contains("col=5"));
        assert!(synced.state.unwrap().contains("\"dnd_until\": 1"));
        let written = core.config_text();
        let again = core.sync(written);
        assert!(again.config.is_none() && again.state.is_none() && again.event.is_none());
    }

    #[test]
    fn an_edit_on_disk_wins_over_one_not_written_yet() {
        let (mut core, _) = Core::open(Some(TEXT.into()), None, "");
        core.change_config(Rev::default(), vec![place(5)]);
        let theirs = TEXT.replace("col=0", "col=9");
        let synced = core.sync(Some(theirs.clone()));
        assert!(synced.config.is_none(), "theirs isn't written over");
        let Some(Event::Config(config)) = synced.event else {
            panic!("the dashboard isn't told");
        };
        assert_eq!(config.file.text(), theirs);
        assert_eq!(
            config.file.ids(),
            [WidgetId(1)],
            "the clock is still the clock"
        );
        // A change made on the version before is too late.
        core.change_config(Rev::default(), vec![place(5)]);
        assert!(core.sync(Some(theirs.clone())).config.is_none());
        core.change_config(config.rev, vec![place(5)]);
        assert!(core.sync(Some(theirs)).config.unwrap().contains("col=5"));
    }

    #[test]
    fn a_broken_file_is_left_alone_until_it_parses() {
        let (mut core, _) = Core::open(Some(TEXT.into()), None, "");
        let synced = core.sync(Some("layout {".into()));
        assert!(matches!(synced.event, Some(Event::Broken(_))));
        assert!(
            core.change_config(Rev(1), vec![place(5)]).is_some(),
            "refused"
        );
        assert!(core.sync(Some("layout {".into())).config.is_none());
        let synced = core.sync(Some(TEXT.into()));
        assert!(matches!(synced.event, Some(Event::Config(_))));
        assert!(core.change_config(Rev(2), vec![place(5)]).is_none());
    }

    #[test]
    fn a_newer_config_is_read_and_not_written_over() {
        let newer = format!("version {}\n{TEXT}", CONFIG_VERSION + 1);
        let (mut core, saved) = Core::open(Some(newer.clone()), None, "");
        assert_eq!(saved.config.unwrap().file.text(), newer, "read");
        let refused = core.change_config(Rev::default(), vec![place(5)]);
        assert!(refused.unwrap().contains("newer niri-dash"));
        assert!(core.sync(Some(newer.clone())).config.is_none());
        // Taken back to this version by hand, it is edited again.
        let ours = format!("version {CONFIG_VERSION}\n{TEXT}");
        let synced = core.sync(Some(ours));
        let Some(Event::Config(config)) = synced.event else {
            panic!("the dashboard isn't told");
        };
        assert!(core.change_config(config.rev, vec![place(5)]).is_none());
        assert!(core.sync(None).config.unwrap().contains("col=5"));
    }

    #[test]
    fn state_json_says_its_version() {
        let (mut core, saved) = Core::open(None, Some(r#"{"timer_secs":60}"#.into()), TEXT);
        assert_eq!(
            saved.state.timer_secs, 60,
            "a file without a version is read"
        );
        core.change_state(StateOp::Dnd(Some(1)));
        let text = core.sync(None).state.unwrap();
        let disk: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(disk["version"], STATE_VERSION);
        assert_eq!(disk["timer_secs"], 60);
        assert!(
            text.trim_start_matches("{")
                .trim_start()
                .starts_with(r#""version""#)
        );
    }

    #[test]
    fn a_newer_state_json_is_read_and_not_written_over() {
        let newer = format!(
            r#"{{"version":{},"timer_secs":60,"new":1}}"#,
            STATE_VERSION + 1
        );
        let (mut core, saved) = Core::open(None, Some(newer), TEXT);
        assert_eq!(saved.state.timer_secs, 60);
        core.change_state(StateOp::Dnd(Some(1)));
        assert_eq!(core.state().dnd_until, Some(1), "kept while it runs");
        assert!(core.sync(None).state.is_none());
    }

    #[test]
    fn a_widget_added_by_the_dashboard_keeps_its_id() {
        let (mut core, _) = Core::open(Some(TEXT.into()), None, "");
        core.change_config(
            Rev::default(),
            vec![Op::Add {
                id: WidgetId(7),
                before: None,
                widget: Widget {
                    name: "volume".into(),
                    at: Rect {
                        col: 4,
                        row: 0,
                        w: 2,
                        h: 2,
                    },
                    shape: Shape::Round,
                    default_shape: Shape::Round,
                    pinned: false,
                    settings: Vec::new(),
                },
            }],
        );
        let config = core.config().unwrap();
        assert_eq!(config.file.ids(), [WidgetId(1), WidgetId(7)]);
        assert_eq!(config.file.next_id(), 8);
    }
}
