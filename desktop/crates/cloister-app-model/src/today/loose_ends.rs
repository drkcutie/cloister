//! The Loose Ends tile on Today (doc 59): the open Loose Ends with a count, a way to capture
//! one, and ticking one to let it go. Both go to the account as the Shutdown Ritual's do, so
//! what is captured here comes back in tonight's Ritual and what is let go doesn't.

use cloister_core::{Command, State};

use super::Info;
use crate::day_plan::PlanBackend;
use crate::notice::Notice;

/// The Loose Ends tile: "Loose Ends ⓘ", a count, the open ones oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooseEndsTile {
    pub title: &'static str,
    pub info: Info,
    /// "3".
    pub count: String,
    /// Oldest first (carried from earlier days too).
    pub items: Vec<LooseEndRow>,
}

/// One open Loose End.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooseEndRow {
    pub id: String,
    pub text: String,
}

impl LooseEndsTile {
    pub(super) fn of(state: &State) -> Self {
        LooseEndsTile {
            title: "Loose Ends",
            info: Info::LooseEnds,
            count: state.loose_ends.len().to_string(),
            items: state
                .loose_ends
                .iter()
                .map(|l| LooseEndRow {
                    id: l.id.clone(),
                    text: l.text.clone(),
                })
                .collect(),
        }
    }

    /// Capture a Loose End. `None` when recorded, else what is so.
    pub fn capture(&self, backend: &impl PlanBackend, text: &str) -> Option<Notice> {
        send(
            backend,
            &Command::CaptureLooseEnd {
                loose_end_id: cloister_sync::new_block_id(),
                text: text.into(),
            },
        )
    }

    /// Let a Loose End go: it leaves the list, and the Shutdown Ritual no longer shows it.
    pub fn let_go(&self, backend: &impl PlanBackend, id: &str) -> Option<Notice> {
        send(
            backend,
            &Command::CloseLooseEnd {
                loose_end_id: id.into(),
            },
        )
    }
}

fn send(backend: &impl PlanBackend, command: &Command) -> Option<Notice> {
    match backend.send(command) {
        Ok(None) => None,
        Ok(Some(code)) => Some(Notice::refused(&code, &Default::default())),
        Err(_) => Some(Notice::what_is_so(
            "The backend can't be reached. Loose Ends stay as they are.",
        )),
    }
}
