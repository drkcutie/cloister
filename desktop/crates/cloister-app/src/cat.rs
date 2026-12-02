//! The Cat, drawn: placeholder art keyed by [`CatArt`](cloister_app_model::CatArt), layered
//! parts in the Day and Night palettes (`cat_rig`), so the commissioned poses (#25) replace how
//! the parts are drawn without touching the screens or the motion. It breathes, blinks and
//! flicks its tail, and reacts as the app model says (#51); all of it held still under the
//! system's reduce-motion setting. No pose is negative (ADR 0006): away is an empty cushion.

use cloister_app_model::{idle_motion, CatFrame, CatMoment, CatView};
use gpui_kit::*;

use crate::theme::Palette;

/// How long a reading of the system's reduce-motion setting holds before it is read again:
/// screens ask on every frame, and a change applies within this, without a restart.
const REDUCE_MOTION_FRESH: std::time::Duration = std::time::Duration::from_secs(2);

/// Whether the system asks for reduced motion now (`CLOISTER_REDUCE_MOTION=on|off` overrides,
/// for manual checks). Re-read every [`REDUCE_MOTION_FRESH`], so changing the setting applies
/// while the app runs.
pub fn reduce_motion() -> bool {
    match std::env::var("CLOISTER_REDUCE_MOTION").as_deref() {
        Ok("on") => return true,
        Ok("off") => return false,
        _ => {}
    }
    static LAST: std::sync::Mutex<Reading> = std::sync::Mutex::new(Reading::new());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    last.get(std::time::Instant::now(), system_reduce_motion)
}

/// gpui-kit reads the system's setting for its own motion (the press, tab rules, springs);
/// make `CLOISTER_REDUCE_MOTION` override it there too, so one switch holds everywhere (#55).
pub fn apply_reduce_motion_override(cx: &mut App) {
    use gpui_kit::base::{set_reduce_motion_preference, ReduceMotionPreference};
    match std::env::var("CLOISTER_REDUCE_MOTION").as_deref() {
        Ok("on") => set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx),
        Ok("off") => set_reduce_motion_preference(ReduceMotionPreference::Allow, cx),
        _ => {}
    }
}

/// The last reading of a setting, and when it was taken.
struct Reading {
    at: Option<std::time::Instant>,
    value: bool,
}

impl Reading {
    const fn new() -> Self {
        Reading {
            at: None,
            value: false,
        }
    }

    /// The setting at `now`: the last reading while it is fresh, else `read` again.
    fn get(&mut self, now: std::time::Instant, read: impl FnOnce() -> bool) -> bool {
        let fresh = self
            .at
            .is_some_and(|at| now.saturating_duration_since(at) < REDUCE_MOTION_FRESH);
        if !fresh {
            self.value = read();
            self.at = Some(now);
        }
        self.value
    }
}

#[cfg(target_os = "macos")]
fn system_reduce_motion() -> bool {
    std::process::Command::new("defaults")
        .args(["read", "com.apple.universalaccess", "reduceMotion"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "1")
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn system_reduce_motion() -> bool {
    std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "false")
        .unwrap_or(false)
}

/// Windows: "Show animations in Windows" off (`SPI_GETCLIENTAREAANIMATION`).
#[cfg(windows)]
fn system_reduce_motion() -> bool {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut animations: BOOL = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL through pvparam, which points at one.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animations as *mut BOOL).cast(),
            0,
        )
    };
    ok != 0 && animations == 0
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn system_reduce_motion() -> bool {
    false
}

/// The Cat at `size` px square, in its scene's pose, with the idle motion the model gives it
/// (breathing, and awake a blink and a tail flick; still under reduce-motion). Named for screen
/// readers by its description.
pub fn figure(p: &Palette, cat: &CatView, size: f32, id: &str) -> AnyElement {
    let moment = CatMoment {
        deep_session: false,
        reduce_motion: reduce_motion(),
    };
    let frame = CatFrame {
        art: cat.art,
        tween: None,
        perked: None,
        perked_since: None,
        idle: idle_motion(cat.art, moment),
    };
    companion(p, cat, frame, size, id)
}

/// A Cat that reacts ([`cloister_app_model::CatCompanion`]): `frame` says its pose, the
/// reaction gliding into it, whether it's perked up, and its idle motion. `cat` names it.
pub fn companion(p: &Palette, cat: &CatView, frame: CatFrame, size: f32, id: &str) -> AnyElement {
    div()
        .id(SharedString::from(format!("cat-{id}")))
        .role(Role::Image)
        .aria_label(cat.description.clone())
        .flex_none()
        .size(px(size))
        .overflow_hidden()
        .child(crate::cat_rig::animated(p, frame, size, id))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    use super::{Reading, REDUCE_MOTION_FRESH};

    #[test]
    fn a_changed_reduce_motion_setting_applies_without_a_restart() {
        let system = Cell::new(false);
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            system.get()
        };
        let start = Instant::now();
        let mut reading = Reading::new();
        assert!(!reading.get(start, read));
        system.set(true);
        // Asked again on the next frame: the fresh reading answers, the system isn't asked.
        assert!(!reading.get(start + Duration::from_millis(16), read));
        assert_eq!(reads.get(), 1);
        // Once it is stale the system is read again, and the change applies.
        assert!(reading.get(start + REDUCE_MOTION_FRESH, read));
        assert_eq!(reads.get(), 2);
        system.set(false);
        assert!(!reading.get(start + REDUCE_MOTION_FRESH * 2, read));
    }
}
