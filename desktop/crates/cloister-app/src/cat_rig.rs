//! The Cat's layered parts and how they move (#51, `docs/design/51-cat-motion-and-reactions.md`).
//!
//! Every pose is the same [`Rig`]: a cushion, a tail, a body, two legs, a head, two ears and two
//! eyes, each a box in a 96 by 96 square. A reaction glides each part from one pose's box to the
//! next ([`tweened`]); the idle loops (breath, blink, tail flick) nudge the boxes
//! ([`alive`]). The commissioned art (#25) replaces how a part is drawn ([`draw`]), not the
//! boxes, so the motion stays. The app model decides which pose, reaction and loops play
//! (`cloister_app_model::CatCompanion`); this only draws them.

use std::f32::consts::PI;
use std::time::Instant;

use cloister_app_model::{CatArt, CatFrame, CatReaction, Glance};
use gpui_kit::*;

use crate::theme::{motion, Palette};

/// One part: where it is in the 96 by 96 box, and how visible.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    alpha: f32,
}

const fn at(x: f32, y: f32, w: f32, h: f32) -> Part {
    Part {
        x,
        y,
        w,
        h,
        alpha: 1.,
    }
}

const fn hidden(x: f32, y: f32, w: f32, h: f32) -> Part {
    Part {
        x,
        y,
        w,
        h,
        alpha: 0.,
    }
}

impl Part {
    fn lerp(self, to: Part, t: f32) -> Part {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Part {
            x: l(self.x, to.x),
            y: l(self.y, to.y),
            w: l(self.w, to.w),
            h: l(self.h, to.h),
            alpha: l(self.alpha, to.alpha),
        }
    }

    fn up(mut self, by: f32) -> Part {
        self.y -= by;
        self
    }
}

/// A pose: every part, back to front.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rig {
    cushion: Part,
    tail: Part,
    body: Part,
    legs: [Part; 2],
    head: Part,
    ears: [Part; 2],
    eyes: [Part; 2],
}

impl Rig {
    fn lerp(self, to: Rig, t: f32) -> Rig {
        let pair = |a: [Part; 2], b: [Part; 2]| [a[0].lerp(b[0], t), a[1].lerp(b[1], t)];
        Rig {
            cushion: self.cushion.lerp(to.cushion, t),
            tail: self.tail.lerp(to.tail, t),
            body: self.body.lerp(to.body, t),
            legs: pair(self.legs, to.legs),
            head: self.head.lerp(to.head, t),
            ears: pair(self.ears, to.ears),
            eyes: pair(self.eyes, to.eyes),
        }
    }
}

/// Low and round, head tucked, eyes shut, tail around: asleep.
const ASLEEP: Rig = Rig {
    cushion: at(10., 70., 76., 14.),
    tail: at(14., 66., 48., 6.),
    body: at(18., 50., 60., 26.),
    legs: [hidden(24., 66., 6., 8.), hidden(62., 66., 6., 8.)],
    head: at(56., 44., 26., 22.),
    ears: [at(60., 38., 10., 10.), at(72., 38., 10., 10.)],
    eyes: [at(62., 54., 6., 2.), at(72., 54., 6., 2.)],
};

/// Tighter, tail wrapped over its paws, head down: curled up for the night.
const CURLED: Rig = Rig {
    cushion: at(10., 70., 76., 14.),
    tail: at(20., 64., 52., 8.),
    body: at(22., 50., 56., 26.),
    legs: [hidden(28., 66., 6., 8.), hidden(60., 66., 6., 8.)],
    head: at(52., 48., 26., 22.),
    ears: [at(56., 42., 10., 10.), at(68., 42., 10., 10.)],
    eyes: [at(58., 58., 6., 2.), at(68., 58., 6., 2.)],
};

/// Up on its feet, coming over, eyes open.
const WAKING: Rig = Rig {
    cushion: hidden(10., 70., 76., 14.),
    tail: at(10., 40., 6., 22.),
    body: at(20., 48., 52., 24.),
    legs: [at(24., 70., 6., 14.), at(62., 70., 6., 14.)],
    head: at(56., 26., 28., 26.),
    ears: [at(58., 20., 10., 10.), at(74., 20., 10., 10.)],
    eyes: [at(63., 36., 4., 4.), at(74., 36., 4., 4.)],
};

/// Long and low, front paws out: halfway through a stretch.
const STRETCH: Rig = Rig {
    cushion: Part {
        alpha: 0.5,
        ..at(10., 70., 76., 14.)
    },
    tail: at(2., 44., 6., 20.),
    body: at(8., 56., 72., 18.),
    legs: [at(12., 70., 6., 12.), at(72., 72., 10., 8.)],
    head: at(66., 50., 24., 20.),
    ears: [at(68., 44., 10., 10.), at(80., 44., 10., 10.)],
    eyes: [at(72., 58., 5., 2.), at(82., 58., 5., 2.)],
};

/// Sitting, tail curled at its feet.
const SITTING: Rig = Rig {
    cushion: hidden(10., 70., 76., 14.),
    tail: at(20., 78., 40., 6.),
    body: at(30., 40., 36., 44.),
    legs: [hidden(34., 76., 6., 8.), hidden(56., 76., 6., 8.)],
    head: at(32., 18., 32., 28.),
    ears: [at(34., 12., 10., 10.), at(52., 12., 10., 10.)],
    eyes: [at(40., 28., 4., 4.), at(52., 28., 4., 4.)],
};

fn rig(art: CatArt) -> Rig {
    match art {
        CatArt::AsleepInCorner | CatArt::Asleep => ASLEEP,
        CatArt::CurledUp => CURLED,
        CatArt::Waking => WAKING,
        CatArt::Idle => SITTING,
        // Eyes half shut: settled.
        CatArt::Calm => Rig {
            eyes: [at(40., 29., 4., 2.), at(52., 29., 4., 2.)],
            ..SITTING
        },
        // Ears raised high, eyes wide: a Friend rang the Bell.
        CatArt::Belled => Rig {
            ears: [at(34., 4., 10., 16.), at(52., 4., 10., 16.)],
            eyes: [at(40., 28., 5., 5.), at(52., 28., 5., 5.)],
            ..SITTING
        },
        // Out of view: only its cushion (and paw marks, drawn with it).
        CatArt::Away => {
            let gone = |p: Part| Part { alpha: 0., ..p };
            Rig {
                cushion: at(10., 70., 76., 14.),
                tail: gone(SITTING.tail),
                body: gone(SITTING.body),
                legs: SITTING.legs,
                head: gone(SITTING.head),
                ears: SITTING.ears.map(gone),
                eyes: SITTING.eyes.map(gone),
            }
        }
    }
}

/// How long `reaction`'s glide takes.
fn duration(reaction: CatReaction) -> std::time::Duration {
    match reaction {
        CatReaction::WakeAndStretch => motion::CAT_WAKE,
        CatReaction::CurlUp => motion::CAT_CURL,
        _ => motion::CAT_SETTLE,
    }
}

fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 {
        2. * t * t
    } else {
        1. - (-2. * t + 2.).powi(2) / 2.
    }
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

/// The pose at `now`: the frame's, or partway through the reaction gliding into it.
fn tweened(frame: &CatFrame, now: Instant) -> (Rig, bool) {
    let to = rig(frame.art);
    let Some(tween) = frame.tween else {
        return (to, false);
    };
    let total = duration(tween.reaction).as_secs_f32();
    let t = (now.saturating_duration_since(tween.started).as_secs_f32() / total).min(1.);
    if t >= 1. {
        return (to, false);
    }
    let from = rig(tween.from);
    let rig = match tween.reaction {
        // Out into a long stretch, then up onto its feet.
        CatReaction::WakeAndStretch if t < 0.5 => from.lerp(STRETCH, ease_in_out(t * 2.)),
        CatReaction::WakeAndStretch => STRETCH.lerp(to, ease_in_out((t - 0.5) * 2.)),
        CatReaction::CurlUp => from.lerp(to, ease_out(t)),
        _ => from.lerp(to, ease_in_out(t)),
    };
    (rig, true)
}

/// Perked up `k` of the way (0 to 1), looking `glance`'s way.
fn perked(mut r: Rig, glance: Glance, k: f32) -> Rig {
    let look = match glance {
        Glance::Left => -2.,
        Glance::Right => 2.,
    } * k;
    r.head = r.head.up(3. * k);
    r.head.x += look / 2.;
    for ear in &mut r.ears {
        *ear = ear.up(7. * k);
        ear.h += 4. * k;
        ear.x += look / 2.;
    }
    for eye in &mut r.eyes {
        *eye = eye.up(3. * k + 0.5 * k);
        eye.h += k;
        eye.x += look;
    }
    r
}

/// The idle loops at `phase` seconds into [`motion::CAT_IDLE`].
fn alive(mut r: Rig, frame: &CatFrame, phase: f32) -> Rig {
    let idle = frame.idle;
    if idle.breathe {
        let b = (1. - (2. * PI * phase / motion::BREATH.as_secs_f32()).cos()) / 2.;
        r.body.y -= 1.5 * b;
        r.body.h += 1.5 * b;
        r.head = r.head.up(0.75 * b);
        r.ears = r.ears.map(|e| e.up(0.75 * b));
        r.eyes = r.eyes.map(|e| e.up(0.75 * b));
    }
    // Twice a loop, never close together: a double blink reads as nervous.
    if idle.blink
        && [3.1_f32, 9.8]
            .iter()
            .any(|&at| (at..at + 0.16).contains(&phase))
    {
        r.eyes = r.eyes.map(|e| Part {
            y: e.y + (e.h - 1.) / 2.,
            h: e.h.min(1.),
            ..e
        });
    }
    if idle.flick_tail && (6.4..7.0).contains(&phase) {
        let s = (PI * (phase - 6.4) / 0.6).sin();
        r.tail = r.tail.up(6. * s);
    }
    r
}

/// The rig drawn at `size` px square.
fn draw(p: &Palette, art: CatArt, r: &Rig, size: f32) -> Div {
    let s = size / 96.;
    let fur = p.art.fur;
    let shade = p.art.fur_shade;
    let cushion = p.art.cushion;
    let eye = p.ink;
    let part = |part: Part, color: Hsla| {
        div()
            .absolute()
            .left(px(part.x * s))
            .top(px(part.y * s))
            .w(px(part.w * s))
            .h(px(part.h * s))
            .bg(color.opacity(part.alpha))
    };
    let mut layers = vec![part(r.cushion, cushion).rounded_full()];
    if art == CatArt::Away {
        // A few paw marks leading off.
        layers.push(part(at(70., 56., 5., 5.), cushion).rounded_full());
        layers.push(part(at(80., 48., 5., 5.), cushion).rounded_full());
    }
    layers.push(part(r.tail, shade).rounded_full());
    layers.extend(r.legs.map(|l| part(l, fur)));
    layers.push(part(r.body, fur).rounded_full());
    layers.push(part(r.head, fur).rounded_full());
    layers.extend(r.ears.map(|e| part(e, fur)));
    layers.extend(r.eyes.map(|e| part(e, eye)));
    div().relative().size(px(size)).children(layers)
}

/// The Cat in `frame` at `size` px square: still when nothing moves, otherwise one loop that
/// runs the idle motion and any glide, re-drawn about 30 times a second.
pub fn animated(p: &Palette, frame: CatFrame, size: f32, id: &str) -> AnyElement {
    let now = Instant::now();
    let perk_moves = frame
        .perked_since
        .is_some_and(|at| now.saturating_duration_since(at) < motion::CAT_PERK);
    let (rig_now, gliding) = tweened(&frame, now);
    if !frame.idle.any() && !gliding && !perk_moves {
        let r = match frame.perked {
            Some(glance) => perked(rig_now, glance, 1.),
            None => rig_now,
        };
        return draw(p, frame.art, &r, size).into_any_element();
    }
    let p = *p;
    let cycle = motion::CAT_IDLE.as_secs_f32();
    div()
        .with_animation(
            SharedString::from(format!("cat-alive-{id}")),
            Animation::new(motion::CAT_IDLE)
                .repeat_synced()
                .with_max_fps(30.),
            move |_, t| {
                let now = Instant::now();
                let (r, _) = tweened(&frame, now);
                let r = match (frame.perked, frame.perked_since) {
                    (Some(glance), Some(at)) => {
                        let k = now.saturating_duration_since(at).as_secs_f32()
                            / motion::CAT_PERK.as_secs_f32();
                        perked(r, glance, ease_out(k.min(1.)))
                    }
                    _ => r,
                };
                draw(&p, frame.art, &alive(r, &frame, t * cycle), size)
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI's own `test` attribute would shadow the standard one.
    use super::rig;
    use cloister_app_model::CatArt;

    #[test]
    fn every_pose_has_its_parts_inside_the_box() {
        for art in [
            CatArt::AsleepInCorner,
            CatArt::Asleep,
            CatArt::CurledUp,
            CatArt::Waking,
            CatArt::Idle,
            CatArt::Calm,
            CatArt::Belled,
            CatArt::Away,
        ] {
            let r = rig(art);
            let parts = [r.cushion, r.tail, r.body, r.head]
                .into_iter()
                .chain(r.legs)
                .chain(r.ears)
                .chain(r.eyes);
            for part in parts {
                assert!(
                    part.x >= 0.
                        && part.y >= 0.
                        && part.x + part.w <= 96.
                        && part.y + part.h <= 96.,
                    "{art:?}: {part:?}"
                );
            }
        }
    }
}
