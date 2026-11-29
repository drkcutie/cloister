//! Sharing your Garth with your cloister (ADR 0006): the switch on the Cloister settings page,
//! off by default and applied at once either way, and a Friend's shared Garth, opened from their
//! name on its own, only to look at. Nothing here ranks Garths or puts two side by side. The
//! backend decides who may see what (`public.friend_garth`, row-level security on
//! `garth_shares`); this turns its answers into what the screens show.

use cloister_sync::{CommandOutcome, Device, Garth, GarthCommand, GarthSharing};

use crate::format::Zone;
use crate::garth::{page_of, GarthPage};
use crate::notice::Notice;

/// The account these screens talk to (the signed-in [`Device`]; a fake in tests). `Err` means
/// the backend couldn't be reached.
pub trait GarthSharingAccount {
    fn sharing(&self) -> Result<GarthSharing, String>;
    fn send_garth(&self, command: GarthCommand) -> Result<CommandOutcome, String>;
    fn friend_garth(&self, account: &str) -> Result<Option<Garth>, String>;
}

impl GarthSharingAccount for Device {
    fn sharing(&self) -> Result<GarthSharing, String> {
        self.garth_sharing().map_err(|e| e.to_string())
    }

    fn send_garth(&self, command: GarthCommand) -> Result<CommandOutcome, String> {
        Device::send_garth(self, command).map_err(|e| e.to_string())
    }

    fn friend_garth(&self, account: &str) -> Result<Option<Garth>, String> {
        Device::friend_garth(self, account).map_err(|e| e.to_string())
    }
}

/// The Cloister settings page's sharing switch, and whose names open a Garth.
#[derive(Debug, Clone, Default)]
pub struct CloisterSettings {
    sharing: GarthSharing,
    pub notice: Option<Notice>,
}

impl CloisterSettings {
    /// Re-read who shares from the backend. Offline, the last answer stays.
    pub fn refresh(&mut self, account: &impl GarthSharingAccount) {
        match account.sharing() {
            Ok(sharing) => self.sharing = sharing,
            Err(_) => self.notice = Some(offline()),
        }
    }

    /// Your Friends can open your Garth.
    pub fn shares(&self) -> bool {
        self.sharing.you
    }

    /// What the switch means in its current position.
    pub fn switch_line(&self) -> &'static str {
        if self.shares() {
            "On: your Friends can open your Garth from your name, to look at, one at a time."
        } else {
            "Off: your Garth is yours alone. Your Receipts are shared either way."
        }
    }

    /// Turn sharing on or off. Either way it applies at once.
    pub fn set_sharing(&mut self, account: &impl GarthSharingAccount, on: bool) {
        let command = if on {
            GarthCommand::ShareGarth
        } else {
            GarthCommand::StopSharingGarth
        };
        match account.send_garth(command) {
            Ok(CommandOutcome::Accepted) => {
                self.refresh(account);
                self.notice = Some(Notice::recorded(if on {
                    "Your Friends can now open your Garth from your name."
                } else {
                    "Your Garth is hidden from your cloister again, starting now."
                }));
            }
            Ok(CommandOutcome::Rejected { reason }) => {
                eprintln!("cloister: Garth sharing refused: {reason}");
                self.notice = Some(Notice::what_is_so("Your Garth's sharing didn't change."));
            }
            Err(_) => self.notice = Some(offline()),
        }
    }

    /// Whether the Friend `account`'s name opens their Garth: they share it with you.
    pub fn can_open(&self, account: &str) -> bool {
        self.sharing.friends.iter().any(|a| a == account)
    }
}

fn offline() -> Notice {
    Notice::what_is_so("Offline, still enforcing. Sharing your Garth needs a connection.")
}

/// One Friend's Garth, opened from their name: view only, and alone on the screen.
#[derive(Debug, Clone)]
pub struct FriendGarth {
    name: String,
    garth: Option<Garth>,
    pub notice: Option<Notice>,
}

impl FriendGarth {
    /// Read the Garth of Friend `account` (shown as `name`) from the backend.
    pub fn open(account: &impl GarthSharingAccount, friend: &str, name: &str) -> Self {
        let (garth, notice) = match account.friend_garth(friend) {
            Ok(Some(garth)) => (Some(garth), None),
            Ok(None) => (
                None,
                Some(Notice::what_is_so(format!(
                    "{name} isn't sharing their Garth."
                ))),
            ),
            Err(_) => (
                None,
                Some(Notice::what_is_so(
                    "Offline, still enforcing. A Friend's Garth needs a connection.",
                )),
            ),
        };
        FriendGarth {
            name: name.to_string(),
            garth,
            notice,
        }
    }

    pub fn title(&self) -> String {
        format!("{}'s Garth", self.name)
    }

    pub fn line(&self) -> String {
        format!(
            "Shared by {}. Only to look at: Garths are never compared.",
            self.name
        )
    }

    /// Their Garth as the Garth screen shows one, or None while it isn't shared with you.
    pub fn page(&self, zone: &Zone) -> Option<GarthPage> {
        self.garth.as_ref().map(|g| {
            let mut page = page_of(g, zone);
            if page.pieces.is_empty() {
                page.summary = format!("{}'s Garth is just beginning.", self.name);
            }
            page
        })
    }
}
