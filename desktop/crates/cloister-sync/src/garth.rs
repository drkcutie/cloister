//! The signed-in account's own Garth (`public.garth`, `fixtures/garth`). The backend derives it
//! from the account's Deep Sessions and Receipts every time it is read, so it is the same on every
//! Device and only ever grows; nothing here works it out, works offline or is mirrored.
//!
//! Sharing it with your cloister ([`GarthCommand`]) is off by default. A Friend who shares can
//! be read one at a time ([`Device::friend_garth`]), never in the cloister view.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{CommandOutcome, Device, Error, Result};

/// What `public.garth` returns.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct Garth {
    /// Every deep minute ever, counted as the Weekly Review counts them.
    pub deep_minutes: u32,
    /// Growth and Milestone pieces, in the order they were earned.
    pub pieces: Vec<GarthPiece>,
    /// The Milestones reached, first reached first.
    pub milestones: Vec<Milestone>,
    /// The ids of the pieces earned this local ISO week, in the order they were earned.
    pub this_week: Vec<String>,
    /// The account's Cat: its name and the pose the backend works out for it now.
    #[serde(default)]
    pub cat: Cat,
}

/// The account's Cat (GLOSSARY "Reward").
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct Cat {
    /// None until you name it.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub pose: CatPose,
}

/// The pose the backend works out from what Cloister recorded, highest priority first. None
/// is negative: after a Fell Off day the Cat is simply away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CatPose {
    /// In a Deep Session right now.
    Deep,
    /// A Rest Day or Evening Lockdown.
    Asleep,
    /// Today's ritual is done.
    Calm,
    /// The latest Receipt is Fell Off: out of view, nothing more.
    Away,
    #[default]
    Idle,
}

/// Name the account's Cat (`set_cat_name`), or clear its name with None. Rejection:
/// `invalid_cat_name` (more than 40 characters).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename = "set_cat_name")]
pub struct SetCatName {
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GarthPiece {
    /// `flagstone_1`, `herb_bed_1`... or a Milestone's `milestone_7`: the key for its art.
    pub id: String,
    pub earned_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Milestone {
    /// The Streak length reached: 7, 30 or 100 Locked In Workdays.
    pub streak: u32,
    /// The id of its piece.
    pub piece: String,
    /// The local date the Streak first reached it.
    pub date: NaiveDate,
    pub earned_at: DateTime<Utc>,
}

/// Sharing your Garth with your cloister, in the backend's JSON form. Off until you share it;
/// both apply at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GarthCommand {
    ShareGarth,
    StopSharingGarth,
}

impl Device {
    /// The account's Garth as the backend sees it now.
    pub fn garth(&self) -> Result<Garth> {
        let v = self.rpc("garth", json!({}))?;
        serde_json::from_value(v).map_err(|e| Error::Protocol(e.to_string()))
    }

    /// Name the account's Cat (None clears it). Online only: the backend keeps the name, so
    /// it is the same on every Device.
    pub fn set_cat_name(&self, name: Option<&str>) -> Result<CommandOutcome> {
        let cmd = SetCatName {
            name: name.map(str::to_string),
        };
        let answer = self.rpc("command", json!({ "cmd": cmd }))?;
        CommandOutcome::from_answer(&answer)
    }

    /// Share or stop sharing your Garth. Online only: the backend decides.
    pub fn send_garth(&self, command: GarthCommand) -> Result<CommandOutcome> {
        let answer = self.rpc("command", json!({ "cmd": command }))?;
        CommandOutcome::from_answer(&answer)
    }

    /// The Garth of `account` (a Friend's account id), or None unless they are in your
    /// cloister and share it (`public.friend_garth`).
    pub fn friend_garth(&self, account: &str) -> Result<Option<Garth>> {
        let v = self.rpc("friend_garth", json!({ "account": account }))?;
        serde_json::from_value(v).map_err(|e| Error::Protocol(e.to_string()))
    }

    /// Whether you share your Garth, and which Friends in your cloister share theirs (row-level
    /// security shows nobody else's).
    pub fn garth_sharing(&self) -> Result<GarthSharing> {
        #[derive(Deserialize)]
        struct Row {
            user_id: String,
        }
        let rows = self.select("garth_shares?select=user_id&order=user_id")?;
        let rows: Vec<Row> =
            serde_json::from_value(rows).map_err(|e| Error::Protocol(e.to_string()))?;
        let you = self.account_id();
        let (yours, friends): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .map(|r| r.user_id)
            .partition(|id| Some(id) == you.as_ref());
        Ok(GarthSharing {
            you: !yours.is_empty(),
            friends,
        })
    }
}

/// Who shares a Garth, as far as you may know.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GarthSharing {
    /// Your cloister can open your Garth.
    pub you: bool,
    /// The account ids of the Friends in your cloister whose Garth you can open.
    pub friends: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_garth_is_read_from_the_backends_answer() {
        let garth: Garth = serde_json::from_value(json!({
            "deep_minutes": 540,
            "pieces": [
                {"id": "flagstone_1", "earned_at": "2026-01-05T10:00:00Z"},
                {"id": "milestone_7", "earned_at": "2026-01-13T17:10:00Z"}
            ],
            "milestones": [
                {"streak": 7, "piece": "milestone_7", "date": "2026-01-13",
                 "earned_at": "2026-01-13T17:10:00Z"}
            ],
            "this_week": ["milestone_7"]
        }))
        .unwrap();
        assert_eq!(garth.deep_minutes, 540);
        assert_eq!(garth.pieces[1].id, "milestone_7");
        assert_eq!(
            garth.milestones[0].date,
            NaiveDate::from_ymd_opt(2026, 1, 13).unwrap()
        );
        assert_eq!(garth.this_week, ["milestone_7"]);
        assert_eq!(garth.cat, Cat::default(), "no cat key: unnamed and idle");
    }

    #[test]
    fn the_cat_is_read_with_its_name_and_pose() {
        let garth: Garth = serde_json::from_value(json!({
            "deep_minutes": 0, "pieces": [], "milestones": [], "this_week": [],
            "cat": {"name": "Pumpkin", "pose": "away"}
        }))
        .unwrap();
        assert_eq!(garth.cat.name.as_deref(), Some("Pumpkin"));
        assert_eq!(garth.cat.pose, CatPose::Away);
    }

    #[test]
    fn naming_the_cat_is_a_set_cat_name_command() {
        let named = serde_json::to_value(SetCatName {
            name: Some("Pumpkin".into()),
        })
        .unwrap();
        assert_eq!(named, json!({"type": "set_cat_name", "name": "Pumpkin"}));
        let cleared = serde_json::to_value(SetCatName { name: None }).unwrap();
        assert_eq!(cleared, json!({"type": "set_cat_name", "name": null}));
    }

    #[test]
    fn sharing_commands_are_sent_in_the_backends_form() {
        assert_eq!(
            serde_json::to_value(GarthCommand::ShareGarth).unwrap(),
            json!({"type": "share_garth"})
        );
        assert_eq!(
            serde_json::to_value(GarthCommand::StopSharingGarth).unwrap(),
            json!({"type": "stop_sharing_garth"})
        );
    }

    #[test]
    fn a_hidden_garth_reads_as_none() {
        let hidden: Option<Garth> = serde_json::from_value(json!(null)).unwrap();
        assert_eq!(hidden, None);
    }
}
