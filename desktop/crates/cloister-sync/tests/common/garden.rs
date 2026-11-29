//! The Garden's public names in Postgres, and the Garth names they replace. While both exist
//! (the expand step of the rename) every Garden test runs against each, to show the two behave
//! exactly alike; a later migration drops the Garth names, and [`GARTH`] with them.

use serde_json::Value;

#[derive(Clone, Copy, Debug)]
pub struct GardenNames {
    /// `public.<own>()`: the signed-in account's own Garden.
    pub own: &'static str,
    /// `public.<friend>(account)`: a Friend's Garden, when they share it.
    pub friend: &'static str,
    /// The command type that shares your Garden with your cloister.
    pub share: &'static str,
    /// The command type that stops sharing it.
    pub stop_sharing: &'static str,
    /// `public.<shares>`: who shares, as row-level security shows it.
    pub shares: &'static str,
}

pub const GARDEN: GardenNames = GardenNames {
    own: "garden",
    friend: "friend_garden",
    share: "share_garden",
    stop_sharing: "stop_sharing_garden",
    shares: "garden_shares",
};

pub const GARTH: GardenNames = GardenNames {
    own: "garth",
    friend: "friend_garth",
    share: "share_garth",
    stop_sharing: "stop_sharing_garth",
    shares: "garth_shares",
};

/// Every name a Garden test runs against.
pub const BOTH: [GardenNames; 2] = [GARDEN, GARTH];

impl GardenNames {
    /// `cmd`, written with the Garden names (as in `fixtures/garden`), in these names.
    pub fn command(&self, cmd: &Value) -> Value {
        let mut cmd = cmd.clone();
        let renamed = match cmd["type"].as_str() {
            Some(t) if t == GARDEN.share => Some(self.share),
            Some(t) if t == GARDEN.stop_sharing => Some(self.stop_sharing),
            _ => None,
        };
        if let Some(t) = renamed {
            cmd["type"] = t.into();
        }
        cmd
    }
}
