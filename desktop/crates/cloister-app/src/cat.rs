//! The Cat, drawn: placeholder art keyed by [`CatArt::key`], flat shapes in the Day and Night
//! palettes, so the commissioned poses (#25) replace [`parts`] without touching the screens.
//! Sleeping poses breathe in a slow loop ([`motion::BREATH`]), held still under the system's
//! reduce-motion setting. No pose is negative (ADR 0006): away is an empty cushion.

use cloister_app_model::{CatArt, CatView};
use gpui_kit::*;

use crate::theme::{motion, Palette};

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

fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

/// A rectangle at (x, y), w by h, in a 96 by 96 box scaled by `s`.
fn part(s: f32, x: f32, y: f32, w: f32, h: f32, color: Hsla) -> Div {
    div()
        .absolute()
        .left(px(x * s))
        .top(px(y * s))
        .w(px(w * s))
        .h(px(h * s))
        .bg(color)
}

/// The shapes of one pose, in a 96 by 96 box scaled by `s`.
fn parts(p: &Palette, night: bool, art: CatArt, s: f32) -> Vec<Div> {
    let fur = if night { hex(0xC7A27A) } else { hex(0xB4824E) };
    let dark = if night { hex(0x7A5A3C) } else { hex(0x6E4A2A) };
    let cushion = if night { hex(0x2C3C3A) } else { p.sunk };
    let eye = p.ink;
    let ear = |x: f32, y: f32| part(s, x, y, 10., 10., fur);
    match art {
        // Low and round, head tucked, eyes shut, tail around.
        CatArt::AsleepInCorner | CatArt::Asleep | CatArt::CurledUp => vec![
            part(s, 10., 70., 76., 14., cushion).rounded_full(),
            part(s, 18., 50., 60., 26., fur).rounded_full(),
            part(s, 56., 44., 26., 22., fur).rounded_full(),
            ear(60., 38.),
            ear(72., 38.),
            part(s, 62., 54., 6., 2., eye),
            part(s, 72., 54., 6., 2., eye),
            part(s, 14., 66., 48., 6., dark).rounded_full(),
        ],
        // Up on its feet, coming over, eyes open.
        CatArt::Waking => vec![
            part(s, 20., 48., 52., 24., fur).rounded_full(),
            part(s, 24., 70., 6., 14., fur),
            part(s, 62., 70., 6., 14., fur),
            part(s, 56., 26., 28., 26., fur).rounded_full(),
            ear(58., 20.),
            ear(74., 20.),
            part(s, 63., 36., 4., 4., eye),
            part(s, 74., 36., 4., 4., eye),
            part(s, 10., 40., 6., 22., dark).rounded_full(),
        ],
        // Sitting, tail curled at its feet.
        CatArt::Calm | CatArt::Idle => vec![
            part(s, 30., 40., 36., 44., fur).rounded_full(),
            part(s, 32., 18., 32., 28., fur).rounded_full(),
            ear(34., 12.),
            ear(52., 12.),
            part(
                s,
                40.,
                28.,
                4.,
                if art == CatArt::Calm { 2. } else { 4. },
                eye,
            ),
            part(
                s,
                52.,
                28.,
                4.,
                if art == CatArt::Calm { 2. } else { 4. },
                eye,
            ),
            part(s, 20., 78., 40., 6., dark).rounded_full(),
        ],
        // Sitting up, ears raised high, eyes wide: a Friend rang the Bell.
        CatArt::Belled => vec![
            part(s, 30., 40., 36., 44., fur).rounded_full(),
            part(s, 32., 18., 32., 28., fur).rounded_full(),
            part(s, 34., 4., 10., 16., fur),
            part(s, 52., 4., 10., 16., fur),
            part(s, 40., 28., 5., 5., eye),
            part(s, 52., 28., 5., 5., eye),
            part(s, 20., 78., 40., 6., dark).rounded_full(),
        ],
        // Out of view: only its cushion, and a few paw marks leading off.
        CatArt::Away => vec![
            part(s, 10., 70., 76., 14., cushion).rounded_full(),
            part(s, 70., 56., 5., 5., cushion).rounded_full(),
            part(s, 80., 48., 5., 5., cushion).rounded_full(),
        ],
    }
}

/// The Cat at `size` px square, named for screen readers by its description.
pub fn figure(p: &Palette, night: bool, cat: &CatView, size: f32, id: &str) -> AnyElement {
    let s = size / 96.;
    let body = div()
        .relative()
        .size_full()
        .children(parts(p, night, cat.art, s));
    let body = if cat.art.breathing() && !reduce_motion() {
        // A slow breath: the Cat rises a little and settles.
        body.with_animation(
            SharedString::from(format!("cat-breath-{id}")),
            Animation::new(motion::BREATH)
                .repeat()
                .with_easing(pulsating_between(0.0, 1.0)),
            move |el, t| el.top(px(2. * s * (1. - t))),
        )
        .into_any_element()
    } else {
        body.into_any_element()
    };
    div()
        .id(SharedString::from(format!("cat-{id}")))
        .role(Role::Image)
        .aria_label(cat.description.clone())
        .flex_none()
        .size(px(size))
        .overflow_hidden()
        .child(body)
        .into_any_element()
}
