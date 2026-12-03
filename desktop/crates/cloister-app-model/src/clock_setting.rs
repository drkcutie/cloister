//! Whether this Device writes times 12-hour ("1:00 PM", the default) or 24-hour ("13:00").
//! A display preference kept per Device in a small JSON file ([`DeviceSetting`]): never a
//! rule, never synced. The app applies it with [`ClockSetting::apply`], and every
//! [`crate::format::clock`] follows.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::device_setting::DeviceSetting;
use crate::format::{set_hour_cycle, HourCycle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    hour_cycle: HourCycle,
}

/// This Device's 12-hour / 24-hour choice.
#[derive(Debug, Clone)]
pub struct ClockSetting(DeviceSetting<Stored>);

impl ClockSetting {
    /// The setting kept at `path` (missing or unreadable: 12-hour, the default).
    pub fn open(path: impl Into<PathBuf>) -> Self {
        ClockSetting(DeviceSetting::open(path))
    }

    /// `$CLOISTER_CLOCK_SETTING`, else a file in the user's data directory.
    pub fn from_env() -> Self {
        ClockSetting(DeviceSetting::from_env(
            "CLOISTER_CLOCK_SETTING",
            "clock.json",
        ))
    }

    pub fn cycle(&self) -> HourCycle {
        self.0.get().hour_cycle
    }

    /// The switch on the Workday page: kept on this Device only.
    pub fn set(&mut self, cycle: HourCycle) {
        self.0.set(Stored { hour_cycle: cycle });
    }

    /// Make every time the app writes from now on follow this setting.
    pub fn apply(&self) {
        set_hour_cycle(self.cycle());
    }
}
