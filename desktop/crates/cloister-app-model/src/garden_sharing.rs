//! Sharing your Garden with your cloister (ADR 0006): the switch on the Cloister settings page,
//! off by default and applied at once either way, and a Friend's shared Garden, opened from their
//! name on its own, only to look at. Nothing here ranks Gardens or puts two side by side. The
//! backend decides who may see what (`public.friend_garden`, row-level security on
//! `garden_shares`); this turns its answers into what the screens show.

use cloister_sync::{CommandOutcome, Device, Garden, GardenCommand, GardenSharing};

use crate::format::Zone;
use crate::garden::{page_of, GardenPage};
use crate::notice::Notice;

/// The account these screens talk to (the signed-in [`Device`]; a fake in tests). `Err` means
/// the backend couldn't be reached.
pub trait GardenSharingAccount {
    fn sharing(&self) -> Result<GardenSharing, String>;
    fn send_garden(&self, command: GardenCommand) -> Result<CommandOutcome, String>;
    fn friend_garden(&self, account: &str) -> Result<Option<Garden>, String>;
}

impl GardenSharingAccount for Device {
    fn sharing(&self) -> Result<GardenSharing, String> {
        self.garden_sharing().map_err(|e| e.to_string())
    }

    fn send_garden(&self, command: GardenCommand) -> Result<CommandOutcome, String> {
        Device::send_garden(self, command).map_err(|e| e.to_string())
    }

    fn friend_garden(&self, account: &str) -> Result<Option<Garden>, String> {
        Device::friend_garden(self, account).map_err(|e| e.to_string())
    }
}

/// The Cloister settings page's sharing switch, and whose names open a Garden.
#[derive(Debug, Clone, Default)]
pub struct CloisterSettings {
    sharing: GardenSharing,
    pub notice: Option<Notice>,
}

impl CloisterSettings {
    /// Re-read who shares from the backend. Offline, the last answer stays.
    pub fn refresh(&mut self, account: &impl GardenSharingAccount) {
        match account.sharing() {
            Ok(sharing) => self.sharing = sharing,
            Err(_) => self.notice = Some(offline()),
        }
    }

    /// Your Friends can open your Garden.
    pub fn shares(&self) -> bool {
        self.sharing.you
    }

    /// What the switch means in its current position.
    pub fn switch_line(&self) -> &'static str {
        if self.shares() {
            "On: your Friends can open your Garden from your name, to look at, one at a time."
        } else {
            "Off: your Garden is yours alone. Your Receipts are shared either way."
        }
    }

    /// Turn sharing on or off. Either way it applies at once.
    pub fn set_sharing(&mut self, account: &impl GardenSharingAccount, on: bool) {
        let command = if on {
            GardenCommand::ShareGarden
        } else {
            GardenCommand::StopSharingGarden
        };
        match account.send_garden(command) {
            Ok(CommandOutcome::Accepted) => {
                self.refresh(account);
                self.notice = Some(Notice::recorded(if on {
                    "Your Friends can now open your Garden from your name."
                } else {
                    "Your Garden is hidden from your cloister again, starting now."
                }));
            }
            Ok(CommandOutcome::Rejected { reason }) => {
                eprintln!("cloister: Garden sharing refused: {reason}");
                self.notice = Some(Notice::what_is_so("Your Garden's sharing didn't change."));
            }
            Err(_) => self.notice = Some(offline()),
        }
    }

    /// Whether the Friend `account`'s name opens their Garden: they share it with you.
    pub fn can_open(&self, account: &str) -> bool {
        self.sharing.friends.iter().any(|a| a == account)
    }
}

fn offline() -> Notice {
    Notice::what_is_so("Offline, still enforcing. Sharing your Garden needs a connection.")
}

/// One Friend's Garden, opened from their name: view only, and alone on the screen.
#[derive(Debug, Clone)]
pub struct FriendGarden {
    name: String,
    garden: Option<Garden>,
    pub notice: Option<Notice>,
}

impl FriendGarden {
    /// Read the Garden of Friend `account` (shown as `name`) from the backend.
    pub fn open(account: &impl GardenSharingAccount, friend: &str, name: &str) -> Self {
        let (garden, notice) = match account.friend_garden(friend) {
            Ok(Some(garden)) => (Some(garden), None),
            Ok(None) => (
                None,
                Some(Notice::what_is_so(format!("{name}'s Garden is private."))),
            ),
            Err(_) => (
                None,
                Some(Notice::what_is_so(
                    "Offline, still enforcing. A Friend's Garden needs a connection.",
                )),
            ),
        };
        FriendGarden {
            name: name.to_string(),
            garden,
            notice,
        }
    }

    pub fn title(&self) -> String {
        format!("{}'s Garden", self.name)
    }

    pub fn line(&self) -> String {
        format!(
            "Shared by {}. Only to look at: Gardens are never compared.",
            self.name
        )
    }

    /// Their Garden as the Garden screen shows one, or None while it isn't shared with you.
    pub fn page(&self, zone: &Zone) -> Option<GardenPage> {
        self.garden.as_ref().map(|g| {
            let mut page = page_of(g, zone);
            if page.pieces.is_empty() {
                page.summary = format!("{}'s Garden is just beginning.", self.name);
            }
            page
        })
    }
}
