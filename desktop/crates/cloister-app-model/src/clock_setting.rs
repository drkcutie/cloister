//! Whether this Device writes times 12-hour ("1:00 PM", the default) or 24-hour ("13:00").
//! A display preference kept per Device in a small JSON file, like the sound switch: never a
//! rule, never synced. The app applies it with [`ClockSetting::apply`], and every
//! [`crate::format::clock`] follows.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::format::{set_hour_cycle, HourCycle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    hour_cycle: HourCycle,
}

/// This Device's 12-hour / 24-hour choice.
#[derive(Debug, Clone)]
pub struct ClockSetting {
    path: PathBuf,
    cycle: HourCycle,
}

impl ClockSetting {
    /// The setting kept at `path` (missing or unreadable: 12-hour, the default).
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let cycle = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Stored>(&text).ok())
            .map(|s| s.hour_cycle)
            .unwrap_or_default();
        ClockSetting { path, cycle }
    }

    /// `$CLOISTER_CLOCK_SETTING`, else a file in the user's data directory.
    pub fn from_env() -> Self {
        Self::open(
            std::env::var_os("CLOISTER_CLOCK_SETTING")
                .map(PathBuf::from)
                .unwrap_or_else(|| crate::devices::data_dir().join("clock.json")),
        )
    }

    pub fn cycle(&self) -> HourCycle {
        self.cycle
    }

    /// The switch on the Workday page: kept on this Device only.
    pub fn set(&mut self, cycle: HourCycle) {
        self.cycle = cycle;
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = serde_json::to_string(&Stored { hour_cycle: cycle })
            .expect("the setting serializes");
        let _ = std::fs::write(&self.path, text);
    }

    /// Make every time the app writes from now on follow this setting.
    pub fn apply(&self) {
        set_hour_cycle(self.cycle);
    }
}
