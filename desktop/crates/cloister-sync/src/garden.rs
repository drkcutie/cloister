//! The signed-in account's own Garden (`public.garden`, `fixtures/garden`). The backend derives it
//! from the account's Deep Sessions and Receipts every time it is read, so it is the same on every
//! Device and only ever grows; nothing here works it out, works offline or is mirrored.
//!
//! Sharing it with your cloister ([`GardenCommand`]) is off by default. A Friend who shares can
//! be read one at a time ([`Device::friend_garden`]), never in the cloister view.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use cloister_core::Length;

use crate::{CommandOutcome, Device, Error, Pose, Result};

/// What `public.garden` returns.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct Garden {
    /// Every deep minute ever, counted as the Weekly Review counts them.
    pub deep_minutes: u32,
    /// Growth and Milestone pieces, in the order they were earned.
    pub pieces: Vec<GardenPiece>,
    /// The Milestones reached, first reached first.
    pub milestones: Vec<Milestone>,
    /// The ids of the pieces earned this local ISO week, in the order they were earned.
    pub this_week: Vec<String>,
    /// The account's Cat: its name and the pose the backend works out for it now.
    #[serde(default)]
    pub cat: Cat,
    /// The Dachshund's length, as the backend works it out from your Deep Sessions
    /// (`fixtures/length`).
    #[serde(default)]
    pub length: Length,
}

/// The account's Cat (GLOSSARY "Reward").
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct Cat {
    /// None until you name it.
    #[serde(default)]
    pub name: Option<String>,
    /// The one pose the backend works out, as a Friend's Cat has in the cloister view.
    #[serde(default)]
    pub pose: Pose,
}

/// Name the account's Cat (`set_cat_name`), or clear its name with None. Rejection:
/// `invalid_cat_name` (more than 40 characters).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename = "set_cat_name")]
pub struct SetCatName {
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GardenPiece {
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

/// Sharing your Garden with your cloister, in the backend's JSON form. Off until you share it;
/// both apply at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GardenCommand {
    ShareGarden,
    StopSharingGarden,
}

impl Device {
    /// The account's Garden as the backend sees it now.
    pub fn garden(&self) -> Result<Garden> {
        let v = self.rpc("garden", json!({}))?;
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

    /// Share or stop sharing your Garden. Online only: the backend decides.
    pub fn send_garden(&self, command: GardenCommand) -> Result<CommandOutcome> {
        let answer = self.rpc("command", json!({ "cmd": command }))?;
        CommandOutcome::from_answer(&answer)
    }

    /// The Garden of `account` (a Friend's account id), or None unless they are in your
    /// cloister and share it (`public.friend_garden`).
    pub fn friend_garden(&self, account: &str) -> Result<Option<Garden>> {
        let v = self.rpc("friend_garden", json!({ "account": account }))?;
        serde_json::from_value(v).map_err(|e| Error::Protocol(e.to_string()))
    }

    /// Whether you share your Garden, and which Friends in your cloister share theirs (row-level
    /// security shows nobody else's).
    pub fn garden_sharing(&self) -> Result<GardenSharing> {
        #[derive(Deserialize)]
        struct Row {
            user_id: String,
        }
        let rows = self.select("garden_shares?select=user_id&order=user_id")?;
        let rows: Vec<Row> =
            serde_json::from_value(rows).map_err(|e| Error::Protocol(e.to_string()))?;
        let you = self.account_id();
        let (yours, friends): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .map(|r| r.user_id)
            .partition(|id| Some(id) == you.as_ref());
        Ok(GardenSharing {
            you: !yours.is_empty(),
            friends,
        })
    }
}

/// Who shares a Garden, as far as you may know.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GardenSharing {
    /// Your cloister can open your Garden.
    pub you: bool,
    /// The account ids of the Friends in your cloister whose Garden you can open.
    pub friends: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_garden_is_read_from_the_backends_answer() {
        let garden: Garden = serde_json::from_value(json!({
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
        assert_eq!(garden.deep_minutes, 540);
        assert_eq!(garden.pieces[1].id, "milestone_7");
        assert_eq!(
            garden.milestones[0].date,
            NaiveDate::from_ymd_opt(2026, 1, 13).unwrap()
        );
        assert_eq!(garden.this_week, ["milestone_7"]);
        assert_eq!(garden.cat, Cat::default(), "no cat key: unnamed and idle");
    }

    #[test]
    fn the_cat_is_read_with_its_name_and_pose() {
        let garden: Garden = serde_json::from_value(json!({
            "deep_minutes": 0, "pieces": [], "milestones": [], "this_week": [],
            "cat": {"name": "Pumpkin", "pose": "away"}
        }))
        .unwrap();
        assert_eq!(garden.cat.name.as_deref(), Some("Pumpkin"));
        assert_eq!(garden.cat.pose, Pose::Away);
    }

    #[test]
    fn the_dachshunds_length_is_read_from_the_backends_answer() {
        let garden: Garden = serde_json::from_value(json!({
            "deep_minutes": 228, "pieces": [], "milestones": [], "this_week": [],
            "length": {"mm": 338, "today_mm": 15}
        }))
        .unwrap();
        assert_eq!(
            garden.length,
            Length {
                mm: 338,
                today_mm: 15
            }
        );
        let older: Garden = serde_json::from_value(json!({
            "deep_minutes": 0, "pieces": [], "milestones": [], "this_week": []
        }))
        .unwrap();
        assert_eq!(
            older.length,
            Length {
                mm: 300,
                today_mm: 0
            },
            "no length key: 30 cm, nothing today"
        );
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
            serde_json::to_value(GardenCommand::ShareGarden).unwrap(),
            json!({"type": "share_garden"})
        );
        assert_eq!(
            serde_json::to_value(GardenCommand::StopSharingGarden).unwrap(),
            json!({"type": "stop_sharing_garden"})
        );
    }

    #[test]
    fn a_hidden_garden_reads_as_none() {
        let hidden: Option<Garden> = serde_json::from_value(json!(null)).unwrap();
        assert_eq!(hidden, None);
    }
}
