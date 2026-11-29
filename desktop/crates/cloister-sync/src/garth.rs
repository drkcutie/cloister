//! The signed-in account's own Garth (`public.garth`, `fixtures/garth`). The backend derives it
//! from the account's Deep Sessions and Receipts every time it is read, so it is the same on every
//! Device and only ever grows; nothing here works it out, works offline or is mirrored.

use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::json;

use crate::{Device, Error, Result};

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

impl Device {
    /// The account's Garth as the backend sees it now.
    pub fn garth(&self) -> Result<Garth> {
        let v = self.rpc("garth", json!({}))?;
        serde_json::from_value(v).map_err(|e| Error::Protocol(e.to_string()))
    }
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
    }
}
