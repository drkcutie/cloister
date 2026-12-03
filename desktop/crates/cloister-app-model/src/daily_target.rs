//! The Daily Target (ADR 0012): the Deep Hours you aim for in one day, 4 to 8 whole hours.
//! Today's graph measures the day against it. A display preference kept per Device in a small
//! JSON file ([`DeviceSetting`]), like the graph's period: never a rule, never synced.

use std::ops::RangeInclusive;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::device_setting::DeviceSetting;

/// The hours a Daily Target may be.
pub const DAILY_TARGET_HOURS: RangeInclusive<u8> = 4..=8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Stored {
    hours: u8,
}

impl Default for Stored {
    fn default() -> Self {
        Stored {
            hours: *DAILY_TARGET_HOURS.start(),
        }
    }
}

/// This Device's Daily Target.
#[derive(Debug, Clone)]
pub struct DailyTarget(DeviceSetting<Stored>);

impl DailyTarget {
    /// The target kept at `path` (missing or unreadable: 4 hours).
    pub fn open(path: impl Into<PathBuf>) -> Self {
        DailyTarget(DeviceSetting::open(path))
    }

    /// `$CLOISTER_DAILY_TARGET`, else a file in the user's data directory.
    pub fn from_env() -> Self {
        DailyTarget(DeviceSetting::from_env(
            "CLOISTER_DAILY_TARGET",
            "daily-target.json",
        ))
    }

    /// In whole hours, 4 to 8.
    pub fn hours(&self) -> u8 {
        clamp(self.0.get().hours)
    }

    /// Kept on this Device, brought into 4 to 8.
    pub fn set(&mut self, hours: u8) {
        self.0.set(Stored {
            hours: clamp(hours),
        });
    }
}

fn clamp(hours: u8) -> u8 {
    hours.clamp(*DAILY_TARGET_HOURS.start(), *DAILY_TARGET_HOURS.end())
}
