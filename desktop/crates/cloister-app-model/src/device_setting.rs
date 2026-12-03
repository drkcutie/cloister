//! A display preference kept per Device in a small JSON file, like the sound switch: never a
//! rule, never synced. [`crate::ClockSetting`] and [`crate::GraphSetting`] are each one.

use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::Serialize;

/// The value `S` kept at a path on this Device. A missing or unreadable file reads as
/// `S::default()`; a write that fails is let go (it is only a preference).
#[derive(Debug, Clone)]
pub(crate) struct DeviceSetting<S> {
    path: PathBuf,
    value: S,
}

impl<S: Serialize + DeserializeOwned + Default> DeviceSetting<S> {
    /// The setting kept at `path`.
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let value = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        DeviceSetting { path, value }
    }

    /// `$<var>`, else `file` in the user's data directory.
    pub fn from_env(var: &str, file: &str) -> Self {
        Self::open(
            std::env::var_os(var)
                .map(PathBuf::from)
                .unwrap_or_else(|| crate::devices::data_dir().join(file)),
        )
    }

    pub fn get(&self) -> &S {
        &self.value
    }

    /// Keep `value` on this Device.
    pub fn set(&mut self, value: S) {
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = serde_json::to_string(&value).expect("the setting serializes");
        let _ = std::fs::write(&self.path, text);
        self.value = value;
    }
}
