//! Onboarding's Try it (design: `docs/design/54-onboarding-try-it.md`): a real 1-minute Block,
//! not deep, on every Device. One of the sites you ticked opens in your browser, and a ✓ shows
//! once the enforcement service confirms that domain is filtered. When the Block ends: "Well
//! done!", the Cat wakes, then Today.
//!
//! The Block starts through the normal command path: the account decides it (so every Device
//! has it) and the same Block, same id, goes to this Device's service so it holds here at
//! once. Like every Block it can't be cancelled.

use chrono::{DateTime, Duration, Utc};
use cloister_core::{Command, Reason};
use cloister_enforcer::domains::DomainSet;
use cloister_enforcer::ipc::{Request, Response};
use cloister_sync::DeviceSummary;

use crate::begin::{BeginForm, Length};
use crate::blocklists::Rules;
use crate::enforcer::Enforcer;
use crate::format::Zone;
use crate::notice::Notice;

/// Where Try it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TryItPhase {
    /// Not started: "Start a 1-minute Block".
    Ready,
    /// The minute. `confirmed` once the service says the site is filtered (the ✓).
    Blocking {
        confirmed: bool,
        remaining: Duration,
    },
    /// The Block has ended: "Well done!".
    WellDone,
}

/// What Try it says, from the app model so every string lives in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TryItWords {
    pub title: String,
    pub body: String,
    /// Said only when another Device is signed in.
    pub others: Option<String>,
    /// The small line under the words: waiting for Cloister, or the time left.
    pub status: Option<String>,
}

/// The 1-minute Block of onboarding's Try it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TryIt {
    site: String,
    block_id: Option<String>,
    /// Whether this Device's service has the Block (it may have reached only the account).
    handed: bool,
    ends_at: Option<DateTime<Utc>>,
    /// Server time minus local time at the last look.
    offset: Duration,
    confirmed: bool,
    other_devices: Vec<String>,
}

impl TryIt {
    /// Blocks are whole minutes; one is the shortest.
    pub const MINUTES: i64 = 1;

    /// How often the service is asked during the minute.
    pub const EVERY: std::time::Duration = std::time::Duration::from_millis(500);

    /// Try it on `site`, one of the sites ticked in the opener.
    pub fn new(site: impl Into<String>) -> Self {
        TryIt {
            site: site.into(),
            block_id: None,
            handed: false,
            ends_at: None,
            offset: Duration::zero(),
            confirmed: false,
            other_devices: Vec::new(),
        }
    }

    /// Try it again after reopening: `block_id` is the Block started before, if any (kept in
    /// the [`OnboardingJournal`](crate::OnboardingJournal)). It is never started twice, and
    /// never handed to this Device's service again unless the account says it still runs
    /// (see [`TryIt::recall`]): a Block whose end has passed would start anew.
    pub fn resume(site: impl Into<String>, block_id: Option<String>) -> Self {
        let handed = block_id.is_some();
        TryIt {
            block_id,
            handed,
            ..Self::new(site)
        }
    }

    /// Learn a resumed Block's end from `account`, as [`TryIt::start`] does: past its end it
    /// is "Well done!"; still running, this Device's service gets the same Block at the next
    /// check if it hasn't it already. Nothing to do once the end is known.
    pub fn recall<R: Rules>(&mut self, account: Option<&R>, local_now: DateTime<Utc>) {
        let (Some(block_id), None, Some(account)) = (&self.block_id, self.ends_at, account) else {
            return;
        };
        let Ok((state, server_now)) = account.state() else {
            return;
        };
        let Some(block) = state.blocks.iter().find(|b| &b.id == block_id) else {
            return;
        };
        self.offset = server_now - local_now;
        self.ends_at = Some(block.ends_at);
        self.handed = block.ends_at <= server_now;
    }

    /// Whether the Block's end is known yet.
    pub fn knows_end(&self) -> bool {
        self.ends_at.is_some()
    }

    pub fn site(&self) -> &str {
        &self.site
    }

    /// What the browser opens.
    pub fn url(&self) -> String {
        format!("https://{}", self.site)
    }

    pub fn block_id(&self) -> Option<&str> {
        self.block_id.as_deref()
    }

    /// The other Devices signed in to the account (from the Devices list).
    pub fn set_devices(&mut self, devices: &[DeviceSummary]) {
        self.other_devices = devices
            .iter()
            .filter(|d| !d.this_device)
            .map(|d| d.name.clone())
            .collect();
    }

    fn command(&self, block_id: String) -> Command {
        let form = BeginForm {
            length: Length::Preset(Self::MINUTES),
            deep: false,
            ..BeginForm::default()
        };
        form.command(block_id, Self::MINUTES)
    }

    /// Start the Block: through `account` when there is one (it decides, and every Device gets
    /// it), and on this Device's service. Once started, starting again does nothing.
    pub fn start<R: Rules>(
        &mut self,
        account: Option<&R>,
        enforcer: &impl Enforcer,
    ) -> Result<(), Notice> {
        if self.block_id.is_some() {
            return Ok(());
        }
        let block_id = cloister_sync::new_block_id();
        let command = self.command(block_id.clone());
        if let Some(account) = account {
            if let Err(code) = account.send(&command)? {
                return Err(Notice::refusal(&code, None, &Zone::Local));
            }
            // The account has it: it runs on every Device whatever this Device's service says.
            self.block_id = Some(block_id.clone());
            if let Ok((state, _)) = account.state() {
                self.ends_at = state
                    .blocks
                    .iter()
                    .find(|b| b.id == block_id)
                    .map(|b| b.ends_at);
            }
            // The service gets it at the next look if it can't now.
            let _ = self.hand_over(enforcer);
            return Ok(());
        }
        self.block_id = Some(block_id);
        match self.hand_over(enforcer) {
            Ok(()) => Ok(()),
            Err(notice) => {
                self.block_id = None;
                Err(notice)
            }
        }
    }

    /// Give this Device's service the Block. A Block it has already (from the account) is fine.
    fn hand_over(&mut self, enforcer: &impl Enforcer) -> Result<(), Notice> {
        let Some(block_id) = self.block_id.clone() else {
            return Ok(());
        };
        let command = self.command(block_id);
        match enforcer.send(&Request::Command { command }) {
            Ok(Response::Accepted { .. }) => {
                self.handed = true;
                Ok(())
            }
            Ok(Response::Rejected { reason }) if reason == Reason::DuplicateBlock.code() => {
                self.handed = true;
                Ok(())
            }
            Ok(Response::Rejected { reason }) => Err(Notice::refusal(&reason, None, &Zone::Local)),
            Ok(Response::Status { .. }) => Err(Notice::refusal("", None, &Zone::Local)),
            Err(_) => Err(Notice::unreachable()),
        }
    }

    /// Ask the service how the Block stands. True the moment it first confirms the site is
    /// filtered: show the ✓ and open the site.
    pub fn check(&mut self, enforcer: &impl Enforcer, local_now: DateTime<Utc>) -> bool {
        let Some(block_id) = self.block_id.clone() else {
            return false;
        };
        if !self.handed && self.hand_over(enforcer).is_err() {
            return false;
        }
        let Ok(Response::Status {
            server_time,
            blocks,
            enforcement,
            ..
        }) = enforcer.send(&Request::Status)
        else {
            return false;
        };
        self.offset = server_time - local_now;
        if let Some(block) = blocks.iter().find(|b| b.id == block_id) {
            self.ends_at = Some(block.ends_at);
        }
        let filtered = DomainSet::new(&enforcement.blocked_domains).is_blocked(&self.site);
        let ticked = filtered && !self.confirmed;
        self.confirmed |= filtered;
        ticked
    }

    pub fn phase(&self, local_now: DateTime<Utc>) -> TryItPhase {
        if self.block_id.is_none() {
            return TryItPhase::Ready;
        }
        let now = local_now + self.offset;
        match self.ends_at {
            Some(ends_at) if ends_at <= now => TryItPhase::WellDone,
            Some(ends_at) => TryItPhase::Blocking {
                confirmed: self.confirmed,
                remaining: ends_at - now,
            },
            None => TryItPhase::Blocking {
                confirmed: self.confirmed,
                remaining: Duration::minutes(Self::MINUTES),
            },
        }
    }

    /// Back is there only before the Block starts: a Block can't be cancelled.
    pub fn can_go_back(&self, local_now: DateTime<Utc>) -> bool {
        self.phase(local_now) == TryItPhase::Ready
    }

    pub fn words(&self, local_now: DateTime<Utc>) -> TryItWords {
        let site = &self.site;
        match self.phase(local_now) {
            TryItPhase::Ready => TryItWords {
                title: "See it work.".into(),
                body: format!(
                    "Start a 1-minute Block. It isn't a Deep Session, and it holds on every \
                     Device. Cloister then opens {site} in your browser. Like every Block, it \
                     can't be cancelled, so it runs the whole minute."
                ),
                others: None,
                status: None,
            },
            TryItPhase::Blocking {
                confirmed,
                remaining,
            } => TryItWords {
                title: if confirmed {
                    format!("{site} is blocked.")
                } else {
                    format!("Blocking {site}.")
                },
                body: format!("Your browser says it can't reach {site}. That's Cloister."),
                others: match self.other_devices.as_slice() {
                    [] => None,
                    [one] => Some(format!("It's blocked on {one} for the minute too.")),
                    _ => Some("It's blocked on your other Devices for the minute too.".into()),
                },
                status: Some(if confirmed {
                    let s = remaining.num_seconds().max(0);
                    format!("The Block ends in {}:{:02}.", s / 60, s % 60)
                } else {
                    format!("Waiting for Cloister to block {site}.")
                }),
            },
            TryItPhase::WellDone => TryItWords {
                title: "Well done!".into(),
                body: "That was a Block. Your Cat woke up for it. Next, plan your day from \
                       Today."
                    .into(),
                others: None,
                status: None,
            },
        }
    }

    /// How much of the minute is left, from 1 down to 0 (the gauge under the browser).
    pub fn left(&self, local_now: DateTime<Utc>) -> f32 {
        match self.phase(local_now) {
            TryItPhase::Ready => 1.,
            TryItPhase::Blocking { remaining, .. } => (remaining.num_milliseconds() as f32
                / (Self::MINUTES * 60_000) as f32)
                .clamp(0., 1.),
            TryItPhase::WellDone => 0.,
        }
    }
}
