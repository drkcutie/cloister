//! Which period Today's graph shows (Week, Month or Year): it opens on the Week, then remembers
//! the last one chosen. A display preference kept per Device in a small JSON file
//! ([`DeviceSetting`]), like the 12/24-hour choice ([`crate::ClockSetting`]): never a rule,
//! never synced.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::device_setting::DeviceSetting;
use crate::today::GraphPeriod;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    period: GraphPeriod,
}

/// This Device's remembered graph period.
#[derive(Debug, Clone)]
pub struct GraphSetting(DeviceSetting<Stored>);

impl GraphSetting {
    /// The setting kept at `path` (missing or unreadable: the Week).
    pub fn open(path: impl Into<PathBuf>) -> Self {
        GraphSetting(DeviceSetting::open(path))
    }

    /// `$CLOISTER_GRAPH_SETTING`, else a file in the user's data directory.
    pub fn from_env() -> Self {
        GraphSetting(DeviceSetting::from_env(
            "CLOISTER_GRAPH_SETTING",
            "graph.json",
        ))
    }

    pub fn period(&self) -> GraphPeriod {
        self.0.get().period
    }

    /// The switch on the graph tile: kept on this Device only.
    pub fn set(&mut self, period: GraphPeriod) {
        self.0.set(Stored { period });
    }
}
