//! The cloister screen: start a cloister (becoming its Host), the invite to copy, joining from a
//! pasted code with who's in and what Friends see first, the Friends list, leaving and removal.
//! The backend decides everything; this turns its view into what the screen shows and its
//! refusals into calm copy.

use std::path::PathBuf;

use chrono::{DateTime, NaiveDate, Utc};
use cloister_sync::{
    Bell, CloisterCommand, CloisterView, CommandOutcome, Device, Friend, InvitePreview, Receipt,
    Verdict,
};

use crate::cat::{named_cat, CatRow};
use crate::format::{clock, day, Zone};
use crate::garden_sharing::{CloisterSettings, FriendGarden, GardenSharingAccount};
use crate::notice::Notice;
use crate::receipts::{receipt_row, week_row, BellState, ReceiptRow, WeekRow};

/// What a Friend sees about you, shown before you accept an invite.
pub const FRIENDS_SEE: &[&str] = &[
    "Your display name, and that you're in this cloister.",
    "Each day's Receipt once that day closes: whether your Shutdown Ritual was done, deep minutes done against planned, whether you used a Shutdown Delay, or that it was a Rest Day.",
    "Your Streak, and each week your Locked In days, Missed Rituals, Shutdown Delays and a count of Breaches.",
    "Your Cat, whose pose follows your day: its Deep Session pose while you're in one (nothing more about it), calm once your ritual is done, asleep on a Rest Day or in Evening Lockdown, ears up when a Friend rang your Bell.",
];

/// What a Friend never sees.
pub const NEVER_SHARED: &str =
    "Never your Intents, Slot labels, Depth Ratings, Loose Ends or Blocklists.";

/// The most Friends a cloister holds.
pub const CLOISTER_SIZE: usize = 8;

/// The account the screen talks to (the signed-in [`Device`]; a fake in tests).
/// `Err` means the backend couldn't be reached.
pub trait CloisterAccount {
    fn send(&self, command: &CloisterCommand) -> Result<CommandOutcome, String>;
    fn view(&self) -> Result<CloisterView, String>;
    fn preview(&self, token: &str) -> Result<InvitePreview, String>;
}

impl CloisterAccount for Device {
    fn send(&self, command: &CloisterCommand) -> Result<CommandOutcome, String> {
        self.send_cloister(command).map_err(|e| e.to_string())
    }

    fn view(&self) -> Result<CloisterView, String> {
        self.cloister().map_err(|e| e.to_string())
    }

    fn preview(&self, token: &str) -> Result<InvitePreview, String> {
        self.preview_invite(token).map_err(|e| e.to_string())
    }
}

/// The invite token in a pasted code or link (`…/join#<code>`, `cloister://join/<code>`,
/// `?token=<code>`), or None.
pub fn parse_invite(input: &str) -> Option<String> {
    let input = input.trim();
    let last = input
        .rsplit(['/', '#', '=', '?', '&'])
        .next()?
        .to_ascii_lowercase();
    (last.len() == 32 && last.chars().all(|c| c.is_ascii_hexdigit())).then_some(last)
}

/// What the cloister screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloisterPage {
    /// Not in a cloister: start one, or join with a code.
    Outside {
        /// "The Host removed you from your cloister on Wed 7 Jan."
        removed: Option<String>,
    },
    /// An invite looked up, before accepting.
    Preview {
        /// "Ada (Host)", "Ben".
        friends: Vec<String>,
        expires: String,
        friends_see: &'static [&'static str],
        never_shared: &'static str,
    },
    Inside {
        friends: Vec<FriendRow>,
        /// Your newest open invite.
        invite: Option<InviteRow>,
        you_are_host: bool,
        /// "3 of 8 Friends"
        count: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendRow {
    pub account: String,
    pub name: String,
    /// Their Cat, in the backend's pose.
    pub cat: CatRow,
    /// Their Cat's name, once they named it.
    pub cat_name: Option<String>,
    /// Their name opens their Garden: a Friend other than you who shares it with you.
    pub opens_garden: bool,
    /// "Host", "You".
    pub tags: Vec<&'static str>,
    /// "Ben is leaving. It takes effect Mon 12 Jan at 09:00."
    pub leaving: Option<String>,
    /// The Host may remove this Friend.
    pub removable: bool,
    /// "Streak 3": consecutive Locked In Workdays, theirs alone.
    pub streak: String,
    /// Their latest Receipt, once a day of theirs has closed.
    pub latest: Option<ReceiptRow>,
    /// Their recent Receipts, newest first.
    pub history: Vec<ReceiptRow>,
    pub week: Option<WeekRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InviteRow {
    pub code: String,
    /// "Open until Mon 12 Jan at 09:00."
    pub expires: String,
    /// What to send a friend.
    pub share_text: String,
}

/// The cloister screen's state: the backend's last view, an invite being looked at, and the
/// last notice.
#[derive(Debug, Clone, Default)]
pub struct CloisterScreen {
    view: CloisterView,
    looking_at: Option<(String, InvitePreview)>,
    pub notice: Option<Notice>,
}

/// A Friend's name opens their Garden when they aren't you and share it with you.
fn opens_garden(f: &Friend, sharing: &CloisterSettings) -> bool {
    !f.you && sharing.can_open(&f.account)
}

fn when(t: DateTime<Utc>, zone: &Zone) -> String {
    format!("{} at {}", day(t, zone), clock(t, zone))
}

fn offline() -> Notice {
    Notice::what_is_so("Offline, still enforcing. Your cloister needs a connection.")
}

/// Calm copy for a cloister refusal.
pub fn cloister_refusal(code: &str) -> Notice {
    Notice::what_is_so(match code {
        "cloister_full" => "This cloister already has 8 Friends, the most a cloister holds.",
        "invite_expired" => "This invite has expired. Invites last 7 days; ask for a new one.",
        "invite_invalid" => {
            "Cloister doesn't know this invite. It may have been mistyped, or the cloister has ended."
        }
        "already_in_cloister" => {
            "You're already in a cloister. Leave it first; leaving takes effect at your next Workday Start."
        }
        "not_host" => "Only the Host can remove a Friend.",
        "not_a_friend" => "That person isn't a Friend in your cloister.",
        "bell_not_allowed" => "The Bell only rings on a Friend's Fell Off Receipt.",
        "bell_already_rung" => "You've already rung the Bell on this Receipt. Once is enough.",
        "display_name_required" => NAME_REQUIRED,
        "invalid_command" => "A display name is 1 to 40 characters.",
        other => {
            eprintln!("cloister: refused with an unknown code: {other}");
            "Your cloister didn't change."
        }
    })
}

/// A Friend's Receipt as a row, with whether you can ring its Bell.
fn friend_receipt(f: &Friend, r: &Receipt) -> ReceiptRow {
    let mut row = receipt_row(r);
    row.bell = if f.you || r.rest_day || r.verdict != Some(Verdict::FellOff) {
        BellState::None
    } else if f.you_rang.contains(&r.date) {
        BellState::Rung
    } else {
        BellState::Ring
    };
    row
}

const NAME_REQUIRED: &str =
    "Choose the name your Friends will see. It's all they see of who you are.";

fn name_of(input: &str) -> Option<String> {
    let name = input.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The Bells this Device has already notified, kept in a file so a Bell rung while the app
/// wasn't running still notifies at its next start, and none notifies twice.
pub struct BellLog(PathBuf);

fn bell_key(b: &Bell) -> String {
    format!(
        "{}\t{}\t{}",
        b.rung_at.to_rfc3339(),
        b.date,
        b.by.replace('\n', " ")
    )
}

impl BellLog {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        BellLog(path.into())
    }

    /// A file in the user's data directory.
    pub fn from_env() -> Self {
        Self::new(crate::devices::data_dir().join("notified-bells"))
    }

    /// The system notifications for the Bells in `view` this Device hasn't notified yet ("Ben
    /// rang your Bell for Fri 9 Jan."), which are from then on notified.
    pub fn notifications(&self, view: &CloisterView) -> Vec<String> {
        let notified = std::fs::read_to_string(&self.0).unwrap_or_default();
        let notified: Vec<&str> = notified.lines().collect();
        let texts = view
            .bells
            .iter()
            .filter(|b| !notified.contains(&bell_key(b).as_str()))
            .map(|b| {
                format!(
                    "{} rang your Bell for {}.",
                    b.by,
                    b.date.format("%a %-d %b")
                )
            })
            .collect();
        // The view holds the last 14 days of Bells, so the file never grows past them.
        let keys: Vec<String> = view.bells.iter().map(bell_key).collect();
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&self.0, keys.join("\n"));
        texts
    }
}

impl CloisterScreen {
    /// Re-read the cloister from the backend.
    pub fn refresh(&mut self, account: &impl CloisterAccount) {
        match account.view() {
            Ok(view) => self.view = view,
            Err(_) => self.notice = Some(offline()),
        }
    }

    /// Take a view read elsewhere (the app re-reads it when Realtime says it changed).
    pub fn set_view(&mut self, view: CloisterView) {
        self.view = view;
    }

    /// The backend's last view.
    pub fn view(&self) -> &CloisterView {
        &self.view
    }

    /// Open the Garden of Friend `friend` from their name, alone and only to look at (ADR 0006):
    /// None unless their name opens it.
    pub fn open_garden(
        &self,
        account: &impl GardenSharingAccount,
        sharing: &CloisterSettings,
        friend: &str,
    ) -> Option<FriendGarden> {
        let f = self
            .view
            .cloister
            .as_ref()?
            .friends
            .iter()
            .find(|f| f.account == friend && opens_garden(f, sharing))?;
        Some(FriendGarden::open(account, &f.account, &f.display_name))
    }

    /// The page, with whose names open a Garden as `sharing` last read it.
    pub fn page(&self, zone: &Zone, sharing: &CloisterSettings) -> CloisterPage {
        if let Some(c) = &self.view.cloister {
            let you_are_host = c.friends.iter().any(|f| f.you && f.host);
            return CloisterPage::Inside {
                count: format!("{} of {CLOISTER_SIZE} Friends", c.friends.len()),
                you_are_host,
                friends: c
                    .friends
                    .iter()
                    .map(|f| FriendRow {
                        account: f.account.clone(),
                        name: f.display_name.clone(),
                        cat: named_cat(&f.display_name, f.cat_name.as_deref(), f.pose),
                        cat_name: f.cat_name.clone(),
                        opens_garden: opens_garden(f, sharing),
                        tags: [(f.host, "Host"), (f.you, "You")]
                            .into_iter()
                            .filter_map(|(on, tag)| on.then_some(tag))
                            .collect(),
                        leaving: f.leaving_at.map(|t| {
                            let who = if f.you {
                                "You're".to_string()
                            } else {
                                format!("{} is", f.display_name)
                            };
                            format!("{who} leaving. It takes effect {}.", when(t, zone))
                        }),
                        removable: you_are_host && !f.you,
                        streak: format!("Streak {}", f.streak),
                        latest: f.receipts.first().map(|r| friend_receipt(f, r)),
                        history: f.receipts.iter().map(|r| friend_receipt(f, r)).collect(),
                        week: f.week.as_ref().map(week_row),
                    })
                    .collect(),
                invite: c.invites.first().map(|i| InviteRow {
                    code: i.token.clone(),
                    expires: format!("Open until {}.", when(i.expires_at, zone)),
                    share_text: format!(
                        "Join my cloister. In Cloister, open Cloister, choose Join a cloister and paste this code: {}",
                        i.token
                    ),
                }),
            };
        }
        if let Some((
            _,
            InvitePreview::Open {
                friends,
                expires_at,
            },
        )) = &self.looking_at
        {
            return CloisterPage::Preview {
                friends: friends
                    .iter()
                    .map(|f| {
                        if f.host {
                            format!("{} (Host)", f.display_name)
                        } else {
                            f.display_name.clone()
                        }
                    })
                    .collect(),
                expires: format!("Open until {}.", when(*expires_at, zone)),
                friends_see: FRIENDS_SEE,
                never_shared: NEVER_SHARED,
            };
        }
        CloisterPage::Outside {
            removed: self.view.removed_at.map(|t| {
                format!(
                    "The Host removed you from your cloister on {}.",
                    day(t, zone)
                )
            }),
        }
    }

    /// Send `command`; on acceptance re-read the cloister and show `done`.
    fn send(
        &mut self,
        account: &impl CloisterAccount,
        command: CloisterCommand,
        done: impl FnOnce(&CloisterView) -> String,
    ) -> bool {
        match account.send(&command) {
            Ok(CommandOutcome::Accepted) => {
                self.refresh(account);
                self.notice = Some(Notice::recorded(done(&self.view)));
                true
            }
            Ok(CommandOutcome::Rejected { reason }) => {
                self.notice = Some(cloister_refusal(&reason));
                false
            }
            Err(_) => {
                self.notice = Some(offline());
                false
            }
        }
    }

    /// Start a cloister as its Host, seen by Friends as `display_name`.
    pub fn start(&mut self, account: &impl CloisterAccount, display_name: &str) {
        let Some(display_name) = name_of(display_name) else {
            self.notice = Some(Notice::what_is_so(NAME_REQUIRED));
            return;
        };
        let command = CloisterCommand::StartCloister { display_name };
        self.send(account, command, |_| {
            "Your cloister has begun. You're its Host. Create an invite to bring Friends in.".into()
        });
    }

    pub fn create_invite(&mut self, account: &impl CloisterAccount) {
        self.send(account, CloisterCommand::CreateInvite, |_| {
            "Invite created. It's open for 7 days.".into()
        });
    }

    /// Look up a pasted code or link, to show who's in before accepting.
    pub fn look_up(&mut self, account: &impl CloisterAccount, input: &str) {
        self.looking_at = None;
        let Some(token) = parse_invite(input) else {
            self.notice = Some(Notice::what_is_so(
                "That isn't an invite code. Paste the whole code or link you were sent.",
            ));
            return;
        };
        match account.preview(&token) {
            Ok(InvitePreview::Refused { reason }) => self.notice = Some(cloister_refusal(&reason)),
            Ok(open) => {
                self.notice = None;
                self.looking_at = Some((token, open));
            }
            Err(_) => self.notice = Some(offline()),
        }
    }

    /// Whether an invite is being looked at.
    pub fn looking(&self) -> bool {
        self.looking_at.is_some()
    }

    /// Put the invite down without joining.
    pub fn cancel_join(&mut self) {
        self.looking_at = None;
        self.notice = None;
    }

    /// Accept the invite being looked at, seen by Friends as `display_name`. Returns whether
    /// you joined.
    pub fn join(&mut self, account: &impl CloisterAccount, display_name: &str) -> bool {
        let Some((token, _)) = self.looking_at.clone() else {
            return false;
        };
        let Some(display_name) = name_of(display_name) else {
            self.notice = Some(Notice::what_is_so(NAME_REQUIRED));
            return false;
        };
        let command = CloisterCommand::AcceptInvite {
            token,
            display_name,
        };
        let joined = self.send(account, command, |_| "You're in the cloister.".into());
        if joined {
            self.looking_at = None;
        }
        joined
    }

    /// Leave, at your next Workday Start.
    pub fn leave(&mut self, account: &impl CloisterAccount, zone: &Zone) {
        self.send(account, CloisterCommand::LeaveCloister, |view| {
            let at = view
                .cloister
                .as_ref()
                .and_then(|c| c.friends.iter().find(|f| f.you))
                .and_then(|f| f.leaving_at);
            match at {
                Some(t) => format!(
                    "You're leaving your cloister. It takes effect at your next Workday Start, {}.",
                    when(t, zone)
                ),
                None => "You've left your cloister.".into(),
            }
        });
    }

    /// Remove a Friend (Host only), at once.
    pub fn remove(&mut self, account: &impl CloisterAccount, friend: &str) {
        let name = self
            .view
            .cloister
            .as_ref()
            .and_then(|c| c.friends.iter().find(|f| f.account == friend))
            .map(|f| f.display_name.clone())
            .unwrap_or_else(|| "That Friend".into());
        let command = CloisterCommand::RemoveFriend {
            account: friend.to_string(),
        };
        self.send(account, command, |_| {
            format!("{name} is no longer in your cloister.")
        });
    }

    /// Ring the Bell on `friend`'s Fell Off Receipt of `date`.
    pub fn ring(&mut self, account: &impl CloisterAccount, friend: &str, date: NaiveDate) {
        let name = self
            .view
            .cloister
            .as_ref()
            .and_then(|c| c.friends.iter().find(|f| f.account == friend))
            .map(|f| format!("{}'s", f.display_name))
            .unwrap_or_else(|| "their".into());
        let command = CloisterCommand::RingBell {
            friend: friend.to_string(),
            date,
        };
        self.send(account, command, |_| format!("You rang {name} Bell."));
    }

    pub fn dismiss_removal(&mut self, account: &impl CloisterAccount) {
        self.send(account, CloisterCommand::DismissRemovalNotice, |_| {
            String::new()
        });
        self.notice = None;
    }
}

/// An invite pasted before signing in, kept until sign-in completes.
pub struct InviteHold(PathBuf);

impl InviteHold {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        InviteHold(path.into())
    }

    /// A file in the user's data directory.
    pub fn from_env() -> Self {
        Self::new(crate::devices::data_dir().join("held-invite"))
    }

    /// Keep the invite in `input` (a code or link). Err: it isn't an invite.
    pub fn hold(&self, input: &str) -> Result<(), Notice> {
        let token = parse_invite(input).ok_or_else(|| {
            Notice::what_is_so(
                "That isn't an invite code. Paste the whole code or link you were sent.",
            )
        })?;
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(&self.0, token)
            .map_err(|_| Notice::what_is_so("The invite couldn't be kept on this Device."))
    }

    pub fn held(&self) -> Option<String> {
        std::fs::read_to_string(&self.0)
            .ok()
            .and_then(|t| parse_invite(&t))
    }

    pub fn release(&self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
