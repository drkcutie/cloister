//! The Cat, drawn: placeholder art keyed by [`CatArt::key`], flat shapes in the Day and Night
//! palettes, so the commissioned poses (#25) replace [`parts`] without touching the screens.
//! Sleeping poses breathe in a slow loop ([`motion::BREATH`]), held still under the system's
//! reduce-motion setting. No pose is negative (ADR 0006): away is an empty cushion.

use cloister_app_model::{CatArt, CatView};
use gpui_kit::*;

use crate::theme::{motion, Palette};

/// Whether the system asks for reduced motion (`CLOISTER_REDUCE_MOTION=on|off` overrides, for
/// manual checks). Read once.
pub fn reduce_motion() -> bool {
    static REDUCE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        match std::env::var("CLOISTER_REDUCE_MOTION").as_deref() {
            Ok("on") => return true,
            Ok("off") => return false,
            _ => {}
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("defaults")
                .args(["read", "com.apple.universalaccess", "reduceMotion"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "1")
                .unwrap_or(false)
        }
        #[cfg(target_os = "linux")]
        {
            std::process::Command::new("gsettings")
                .args(["get", "org.gnome.desktop.interface", "enable-animations"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "false")
                .unwrap_or(false)
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            false
        }
    });
    *REDUCE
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
