//! The signed-in account's cloister: its Friends, its Host and your open invites. Everything is
//! decided by the backend (`public.command`, `public.cloister_view`, `public.invite_preview`);
//! nothing here works offline, and nothing is mirrored.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{CommandOutcome, Device, Error, Result};

/// A cloister command, in the backend's JSON form. Rejection codes: `already_in_cloister`,
/// `invite_invalid`, `invite_expired`, `cloister_full`, `not_a_friend`, `not_host`,
/// `bell_not_allowed`, `bell_already_rung`, `invalid_command`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CloisterCommand {
    /// Start a cloister and become its Host. Without a display name, the email's local part.
    StartCloister {
        #[serde(skip_serializing_if = "Option::is_none")]
        display_name: Option<String>,
    },
    /// An invite for 7 days; it shows up in [`CloisterInfo::invites`].
    CreateInvite,
    AcceptInvite {
        token: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        display_name: Option<String>,
    },
    /// Takes effect at your next Workday Start.
    LeaveCloister,
    /// Host only; at once.
    RemoveFriend { account: String },
    /// Forget "you were removed".
    DismissRemovalNotice,
    /// Ring the Bell on a Friend's Fell Off Receipt (their account, the Receipt's date): once
    /// per Receipt, never on a Locked In or Rest Day one.
    RingBell { friend: String, date: NaiveDate },
}

/// What `public.cloister_view` returns.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct CloisterView {
    pub cloister: Option<CloisterInfo>,
    /// When the Host removed you, until dismissed or you join another cloister.
    pub removed_at: Option<DateTime<Utc>>,
    /// The Bells Friends rang on your Receipts of the last 14 days, newest first.
    #[serde(default)]
    pub bells: Vec<Bell>,
}

/// A Bell rung on one of your Receipts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Bell {
    /// The ringer's display name.
    pub by: String,
    /// Your Receipt's date.
    pub date: NaiveDate,
    pub rung_at: DateTime<Utc>,
}

/// What a Friend's Cat is doing, worked out by the backend (`fixtures/receipts/poses.json`).
/// `Deep` is the only live signal and says nothing more about the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Pose {
    /// In a Deep Session now.
    Deep,
    /// A Friend rang their Bell recently.
    Belled,
    /// A Rest Day, or Evening Lockdown.
    Asleep,
    /// Today's ritual is done.
    Calm,
    /// Their latest Receipt is Fell Off: the Cat is out of view.
    Away,
    #[default]
    Idle,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CloisterInfo {
    pub id: String,
    pub created_at: DateTime<Utc>,
    /// Longest-standing first.
    pub friends: Vec<Friend>,
    /// Your own invites that are still open, newest first.
    pub invites: Vec<Invite>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Friend {
    /// The account id, for [`CloisterCommand::RemoveFriend`].
    pub account: String,
    pub display_name: String,
    pub host: bool,
    pub you: bool,
    pub joined_at: DateTime<Utc>,
    /// Set once they chose to leave: when it takes effect.
    pub leaving_at: Option<DateTime<Utc>>,
    /// Consecutive Locked In Workdays up to their latest Receipt (theirs alone).
    #[serde(default)]
    pub streak: u32,
    /// 0 to 9, from their Locked In days ever; it never goes down.
    #[serde(default)]
    pub decoration_level: u32,
    /// Their Receipts of the last 14 days that you may see, newest first.
    #[serde(default)]
    pub receipts: Vec<Receipt>,
    /// Their week so far, counting only what you may see.
    #[serde(default)]
    pub week: Option<WeekFigures>,
    #[serde(default)]
    pub pose: Pose,
    /// The dates of their Receipts you rang the Bell on, newest first.
    #[serde(default)]
    pub you_rang: Vec<NaiveDate>,
}

/// One closed day of a Friend, as the cloister sees it (`fixtures/receipts`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Receipt {
    /// The Friend's local date.
    pub date: NaiveDate,
    pub rest_day: bool,
    /// None on a Rest Day.
    #[serde(default)]
    pub verdict: Option<Verdict>,
    /// A copy key (`locked_in_3`, `fell_off_1`, `rest_day_2`...): the same for every viewer.
    pub line: String,
    #[serde(default)]
    pub deep_minutes: Option<u32>,
    #[serde(default)]
    pub planned_deep_minutes: Option<u32>,
    #[serde(default)]
    pub ritual: Option<ReceiptRitual>,
    #[serde(default)]
    pub shutdown_delay: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    LockedIn,
    FellOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptRitual {
    Completed,
    Missed,
}

/// A Friend's ISO week (local) so far.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WeekFigures {
    pub week_start: NaiveDate,
    pub locked_in: u32,
    pub workdays: u32,
    pub missed_rituals: u32,
    pub shutdown_delays: u32,
    /// Only ever a count.
    pub breaches: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Invite {
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

/// What an invited person sees before accepting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvitePreview {
    Open {
        friends: Vec<PreviewFriend>,
        expires_at: DateTime<Utc>,
        /// The name Friends will see unless you choose another.
        your_display_name: String,
    },
    /// The code accepting would be refused with.
    Refused { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PreviewFriend {
    pub display_name: String,
    pub host: bool,
}

impl Device {
    /// Send a cloister command. Online only: the backend decides.
    pub fn send_cloister(&self, command: &CloisterCommand) -> Result<CommandOutcome> {
        let answer = self.rpc("command", json!({ "cmd": command }))?;
        CommandOutcome::from_answer(&answer)
    }

    /// The account's cloister as the backend sees it now.
    pub fn cloister(&self) -> Result<CloisterView> {
        let v = self.rpc("cloister_view", json!({}))?;
        serde_json::from_value(v).map_err(|e| Error::Protocol(e.to_string()))
    }

    /// Who is in the cloister `token` opens, or why it can't be joined.
    pub fn preview_invite(&self, token: &str) -> Result<InvitePreview> {
        #[derive(Deserialize)]
        struct You {
            display_name: String,
        }
        #[derive(Deserialize)]
        struct Answer {
            outcome: String,
            reason: Option<String>,
            friends: Option<Vec<PreviewFriend>>,
            expires_at: Option<DateTime<Utc>>,
            you: Option<You>,
        }
        let v = self.rpc("invite_preview", json!({ "token": token }))?;
        let a: Answer =
            serde_json::from_value(v.clone()).map_err(|e| Error::Protocol(e.to_string()))?;
        match (a.outcome.as_str(), a.reason, a.friends, a.expires_at, a.you) {
            ("accepted", _, Some(friends), Some(expires_at), Some(you)) => {
                Ok(InvitePreview::Open {
                    friends,
                    expires_at,
                    your_display_name: you.display_name,
                })
            }
            ("rejected", Some(reason), ..) => Ok(InvitePreview::Refused { reason }),
            _ => Err(Error::Protocol(v.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_friends_days_are_read_from_the_backends_view() {
        let friend: Friend = serde_json::from_value(json!({
            "account": "a1", "display_name": "Ada", "host": true, "you": false,
            "joined_at": "2026-01-05T09:00:00Z", "leaving_at": null,
            "streak": 2, "decoration_level": 1,
            "receipts": [
                {"date": "2026-01-10", "rest_day": true, "line": "rest_day_2"},
                {"date": "2026-01-09", "rest_day": false, "verdict": "fell_off", "line": "fell_off_4",
                 "deep_minutes": 79, "planned_deep_minutes": 100, "ritual": "missed",
                 "shutdown_delay": true}
            ],
            "week": {"week_start": "2026-01-05", "locked_in": 2, "workdays": 5,
                     "missed_rituals": 1, "shutdown_delays": 1, "breaches": 3}
        }))
        .unwrap();
        assert_eq!(friend.streak, 2);
        assert_eq!(friend.receipts[0].verdict, None);
        assert!(friend.receipts[0].rest_day);
        let workday = &friend.receipts[1];
        assert_eq!(workday.verdict, Some(Verdict::FellOff));
        assert_eq!(workday.ritual, Some(ReceiptRitual::Missed));
        assert_eq!(
            (workday.deep_minutes, workday.planned_deep_minutes),
            (Some(79), Some(100))
        );
        assert!(workday.shutdown_delay);
        assert_eq!(friend.week.unwrap().breaches, 3);
        assert_eq!(friend.pose, Pose::Idle, "an older view has no pose");
    }

    #[test]
    fn poses_and_bells_are_read_from_the_backends_view() {
        let view: CloisterView = serde_json::from_value(json!({
            "cloister": {"id": "c1", "created_at": "2026-01-05T09:00:00Z", "invites": [],
              "friends": [{"account": "a1", "display_name": "Ada", "host": true, "you": false,
                "joined_at": "2026-01-05T09:00:00Z", "leaving_at": null,
                "pose": "belled", "you_rang": ["2026-01-09"]}]},
            "bells": [{"by": "Ben", "date": "2026-01-08", "rung_at": "2026-01-09T10:00:00Z"}],
            "removed_at": null
        }))
        .unwrap();
        let ada = &view.cloister.unwrap().friends[0];
        assert_eq!(ada.pose, Pose::Belled);
        assert_eq!(ada.you_rang, [NaiveDate::from_ymd_opt(2026, 1, 9).unwrap()]);
        assert_eq!(view.bells[0].by, "Ben");
    }

    #[test]
    fn ringing_the_bell_names_the_friend_and_the_receipts_date() {
        let ring = CloisterCommand::RingBell {
            friend: "a1".into(),
            date: NaiveDate::from_ymd_opt(2026, 1, 9).unwrap(),
        };
        assert_eq!(
            serde_json::to_value(&ring).unwrap(),
            json!({"type": "ring_bell", "friend": "a1", "date": "2026-01-09"})
        );
    }
}
