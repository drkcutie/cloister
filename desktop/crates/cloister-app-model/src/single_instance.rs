//! One of a kind: the Shutdown Ritual's kiosk is opened by the ritual launch agent and by
//! "Begin the Shutdown Ritual" on Today, and a second one must not stack on the first. The
//! first process holds an exclusive lock on a file; the operating system lets it go when that
//! process ends, however it ends, so a crash never leaves the ritual locked out.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

/// Held for as long as this process is the one instance.
#[derive(Debug)]
pub struct SingleInstance {
    _file: Option<File>,
}

impl SingleInstance {
    /// Where the Shutdown Ritual's lock lives (`$CLOISTER_RITUAL_LOCK`, or in the app's data
    /// directory).
    pub fn ritual_path() -> PathBuf {
        std::env::var_os("CLOISTER_RITUAL_LOCK")
            .map(PathBuf::from)
            .unwrap_or_else(|| crate::devices::data_dir().join("ritual.lock"))
    }

    /// Become the one instance, or `None` when another process already is. A lock file that
    /// can't be made at all doesn't stop the caller: `Some`, unguarded, is the safer answer
    /// for a ritual that must open.
    pub fn acquire(path: &Path) -> Option<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = match OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
        {
            Ok(file) => file,
            Err(e) => {
                eprintln!("cloister-app: no single-instance lock at {path:?}: {e}");
                return Some(SingleInstance { _file: None });
            }
        };
        match file.try_lock() {
            Ok(()) => Some(SingleInstance { _file: Some(file) }),
            Err(TryLockError::WouldBlock) => None,
            Err(TryLockError::Error(e)) => {
                eprintln!("cloister-app: the single-instance lock at {path:?} failed: {e}");
                Some(SingleInstance { _file: None })
            }
        }
    }
}
