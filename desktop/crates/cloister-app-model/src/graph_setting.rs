//! Which period Today's graph shows (Week, Month or Year): it opens on the Week, then remembers
//! the last one chosen. A display preference kept per Device in a small JSON file, like the
//! 12/24-hour choice ([`crate::ClockSetting`]): never a rule, never synced.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::today::GraphPeriod;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    period: GraphPeriod,
}

/// This Device's remembered graph period.
#[derive(Debug, Clone)]
pub struct GraphSetting {
    path: PathBuf,
    period: GraphPeriod,
}

impl GraphSetting {
    /// The setting kept at `path` (missing or unreadable: the Week).
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let period = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Stored>(&text).ok())
            .map(|s| s.period)
            .unwrap_or_default();
        GraphSetting { path, period }
    }

    /// `$CLOISTER_GRAPH_SETTING`, else a file in the user's data directory.
    pub fn from_env() -> Self {
        Self::open(
            std::env::var_os("CLOISTER_GRAPH_SETTING")
                .map(PathBuf::from)
                .unwrap_or_else(|| crate::devices::data_dir().join("graph.json")),
        )
    }

    pub fn period(&self) -> GraphPeriod {
        self.period
    }

    /// The switch on the graph tile: kept on this Device only.
    pub fn set(&mut self, period: GraphPeriod) {
        self.period = period;
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = serde_json::to_string(&Stored { period }).expect("the setting serializes");
        let _ = std::fs::write(&self.path, text);
    }
}
