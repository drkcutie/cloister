//! The companion's layered parts and how they move (#51, `docs/design/51-cat-motion-and-reactions.md`).
//! The companion is now a dachshund; the model still calls it the Cat until the rename.
//!
//! Every pose is the same [`Rig`]: a bed, a tail, back legs, front legs, a body, a head, an ear
//! and an eye, each a box in a 96 by 96 square, the dog in profile facing right. A reaction
//! glides each part from one pose's box to the next ([`tweened`]); the idle loops (breath,
//! blink, tail wag) nudge the boxes ([`alive`]). Each part is an SVG in
//! `assets/dachshund/<day|night>/`, stretched to its box ([`draw`]): replacing a file changes
//! the art, not the motion. The app model decides which pose, reaction and loops play
//! (`cloister_app_model::CatCompanion`); this only draws them.

use std::f32::consts::PI;
use std::sync::{Arc, LazyLock};
use std::time::Instant;

use cloister_app_model::{BiscuitClick, CatArt, CatFrame, CatReaction, Glance};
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

/// A pose: every part, back to front. The dachshund is in profile, facing right.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rig {
    cushion: Part,
    tail: Part,
    back_legs: Part,
    front_legs: Part,
    front_paws: Part,
    body: Part,
    head: Part,
    ear: Part,
    eye: Part,
}

impl Rig {
    fn lerp(self, to: Rig, t: f32) -> Rig {
        Rig {
            cushion: self.cushion.lerp(to.cushion, t),
            tail: self.tail.lerp(to.tail, t),
            back_legs: self.back_legs.lerp(to.back_legs, t),
            front_legs: self.front_legs.lerp(to.front_legs, t),
            front_paws: self.front_paws.lerp(to.front_paws, t),
            body: self.body.lerp(to.body, t),
            head: self.head.lerp(to.head, t),
            ear: self.ear.lerp(to.ear, t),
            eye: self.eye.lerp(to.eye, t),
        }
    }

    #[cfg(test)]
    fn parts(&self) -> [Part; 9] {
        [
            self.cushion,
            self.tail,
            self.back_legs,
            self.front_legs,
            self.front_paws,
            self.body,
            self.head,
            self.ear,
            self.eye,
        ]
    }
}

/// Lying long on its bed, chin on its front paws, eye shut, tail along the edge: asleep.
const ASLEEP: Rig = Rig {
    cushion: at(6., 70., 84., 18.),
    tail: at(4., 64., 16., 6.),
    back_legs: hidden(18., 66., 16., 8.),
    front_legs: hidden(58., 64., 16., 10.),
    front_paws: at(64., 68., 22., 6.),
    body: at(14., 54., 60., 20.),
    head: at(56., 50., 30., 24.),
    ear: at(60., 54., 12., 18.),
    eye: at(72., 60., 5., 1.4),
};

/// Shorter and rounder, head tucked low, tail wrapped along its side: curled up for the night.
const CURLED: Rig = Rig {
    cushion: at(6., 70., 84., 18.),
    tail: at(16., 68., 46., 6.),
    back_legs: hidden(22., 64., 16., 8.),
    front_legs: hidden(52., 62., 16., 10.),
    front_paws: hidden(56., 68., 18., 5.),
    body: at(20., 50., 50., 21.),
    head: at(50., 52., 28., 22.),
    ear: at(54., 56., 11., 16.),
    eye: at(64., 61., 5., 1.4),
};

/// Up on its short legs, head high, tail up: awake and pleased to see you.
const WAKING: Rig = Rig {
    cushion: hidden(6., 70., 84., 18.),
    tail: at(10., 35., 16., 12.),
    back_legs: at(20., 60., 16., 16.),
    front_legs: at(56., 60., 16., 16.),
    front_paws: hidden(58., 70., 18., 6.),
    body: at(16., 44., 60., 22.),
    head: at(60., 19., 32., 28.),
    ear: at(64., 23., 12., 18.),
    eye: at(76., 28., 4., 4.),
};

/// A play bow: back end up, front paws stretched far out, head low: halfway through a stretch.
const STRETCH: Rig = Rig {
    cushion: Part {
        alpha: 0.5,
        ..at(6., 70., 84., 18.)
    },
    tail: at(8., 35., 16., 14.),
    back_legs: at(16., 56., 16., 20.),
    front_legs: hidden(60., 62., 16., 12.),
    front_paws: at(64., 68., 26., 7.),
    body: at(10., 46., 70., 18.),
    head: at(62., 48., 30., 24.),
    ear: at(66., 52., 12., 17.),
    eye: at(77., 55., 4., 3.),
};

/// Standing, looking out: the long low dog at rest.
const STANDING: Rig = Rig {
    cushion: hidden(6., 70., 84., 18.),
    tail: at(10., 40., 16., 8.),
    back_legs: at(20., 60., 16., 16.),
    front_legs: at(56., 60., 16., 16.),
    front_paws: hidden(58., 70., 18., 6.),
    body: at(16., 44., 60., 22.),
    head: at(58., 22., 32., 28.),
    ear: at(62., 26., 12., 20.),
    eye: at(74., 31., 4., 4.),
};

fn rig(art: CatArt) -> Rig {
    match art {
        CatArt::AsleepInCorner | CatArt::Asleep => ASLEEP,
        CatArt::CurledUp => CURLED,
        CatArt::Waking => WAKING,
        CatArt::Idle => STANDING,
        // Eye half shut: settled.
        CatArt::Calm => Rig {
            eye: at(74., 32.5, 4., 2.),
            ..STANDING
        },
        // Ear lifted, eye wide, tail up: a Friend rang the Bell.
        CatArt::Belled => Rig {
            tail: at(10., 35., 16., 12.),
            ear: at(64., 18., 12., 14.),
            eye: at(73.5, 30.5, 5., 5.),
            ..STANDING
        },
        // Out of view: only its bed (and paw prints, drawn with it).
        CatArt::Away => {
            let gone = |p: Part| Part { alpha: 0., ..p };
            Rig {
                cushion: at(6., 70., 84., 18.),
                tail: gone(STANDING.tail),
                back_legs: gone(STANDING.back_legs),
                front_legs: gone(STANDING.front_legs),
                front_paws: STANDING.front_paws,
                body: gone(STANDING.body),
                head: gone(STANDING.head),
                ear: gone(STANDING.ear),
                eye: gone(STANDING.eye),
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

/// Perked up `k` of the way (0 to 1), looking `glance`'s way: head lifts, the floppy ear
/// lifts and shortens, the eye looks over.
fn perked(mut r: Rig, glance: Glance, k: f32) -> Rig {
    let look = match glance {
        Glance::Left => -1.5,
        Glance::Right => 1.5,
    } * k;
    r.head = r.head.up(3. * k);
    r.head.x += look / 3.;
    r.ear = r.ear.up(5. * k);
    r.ear.h -= 2. * k;
    r.eye = r.eye.up(3.5 * k);
    r.eye.h += 0.5 * k;
    r.eye.x += look;
    r
}

/// The idle loops at `phase` seconds into [`motion::CAT_IDLE`]: breathing, a blink, and a
/// quick tail wag where the Cat had its tail flick.
fn alive(mut r: Rig, frame: &CatFrame, phase: f32) -> Rig {
    let idle = frame.idle;
    if idle.breathe {
        let b = (1. - (2. * PI * phase / motion::BREATH.as_secs_f32()).cos()) / 2.;
        r.body.y -= 1.5 * b;
        r.body.h += 1.5 * b;
        r.head = r.head.up(0.75 * b);
        r.ear = r.ear.up(0.75 * b);
        r.eye = r.eye.up(0.75 * b);
    }
    // Twice a loop, never close together: a double blink reads as nervous.
    if idle.blink
        && [3.1_f32, 9.8]
            .iter()
            .any(|&at| (at..at + 0.16).contains(&phase))
    {
        let e = r.eye;
        r.eye = Part {
            y: e.y + (e.h - 1.) / 2.,
            h: e.h.min(1.),
            ..e
        };
    }
    // Three quick wags, easing in and out.
    if idle.flick_tail && (6.4..7.0).contains(&phase) {
        let t = (phase - 6.4) / 0.6;
        let s = (PI * t).sin() * (3. * 2. * PI * t).sin();
        r.tail = r.tail.up(4. * s);
        r.tail.x -= s.abs();
    }
    r
}

/// How long a click's flourish plays.
fn flourish_length(click: BiscuitClick) -> std::time::Duration {
    std::time::Duration::from_millis(match click {
        BiscuitClick::Wiggle => 600,
        BiscuitClick::TailWag => 500,
        BiscuitClick::EarFlick => 300,
    })
}

/// A click's flourish `t` of the way through (0 to 1): a whole-body wiggle, a tail wag, or an
/// ear flick, each easing in and out so it starts and ends on the pose.
fn flourish(mut r: Rig, click: BiscuitClick, t: f32) -> Rig {
    let envelope = (PI * t).sin();
    match click {
        BiscuitClick::Wiggle => {
            let dx = 2. * envelope * (3. * 2. * PI * t).sin();
            for part in [
                &mut r.tail,
                &mut r.back_legs,
                &mut r.front_legs,
                &mut r.body,
                &mut r.head,
                &mut r.ear,
                &mut r.eye,
            ] {
                part.x += dx;
            }
        }
        BiscuitClick::TailWag => {
            let s = envelope * (2. * 2. * PI * t).sin();
            r.tail = r.tail.up(3. * s);
            r.tail.x -= s.abs();
        }
        BiscuitClick::EarFlick => {
            r.ear = r.ear.up(3. * envelope);
            r.ear.h -= 2. * envelope;
        }
    }
    r
}

/// One set of part images: Day's or Night's.
struct Art {
    cushion: Arc<Image>,
    paw: Arc<Image>,
    tail: Arc<Image>,
    back_legs: Arc<Image>,
    front_legs: Arc<Image>,
    front_paws: Arc<Image>,
    body: Arc<Image>,
    head: Arc<Image>,
    ear: Arc<Image>,
    eye: Arc<Image>,
}

/// The parts in `assets/dachshund/<day|night>/`, compiled in. Replace a file (same name, any
/// size; it is stretched to its part's box) and rebuild to change the art. See
/// `assets/dachshund/README.md`.
macro_rules! art {
    ($mode:literal) => {{
        fn part(bytes: &'static [u8]) -> Arc<Image> {
            Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()))
        }
        Art {
            cushion: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/cushion.svg"
            ))),
            paw: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/paw.svg"
            ))),
            tail: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/tail.svg"
            ))),
            back_legs: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/back_legs.svg"
            ))),
            front_legs: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/front_legs.svg"
            ))),
            front_paws: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/front_paws.svg"
            ))),
            body: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/body.svg"
            ))),
            head: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/head.svg"
            ))),
            ear: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/ear.svg"
            ))),
            eye: part(include_bytes!(concat!(
                "../assets/dachshund/",
                $mode,
                "/eye.svg"
            ))),
        }
    }};
}

static DAY: LazyLock<Art> = LazyLock::new(|| art!("day"));
static NIGHT: LazyLock<Art> = LazyLock::new(|| art!("night"));

/// The rig drawn at `size` px square, with Night's art once the palette is past halfway dark.
fn draw(p: &Palette, art: CatArt, r: &Rig, size: f32) -> Div {
    let s = size / 96.;
    let set: &Art = if p.ground.l < 0.5 { &NIGHT } else { &DAY };
    let part = |part: Part, image: &Arc<Image>| {
        img(image.clone())
            .absolute()
            .left(px(part.x * s))
            .top(px(part.y * s))
            .w(px(part.w * s))
            .h(px(part.h * s))
            .object_fit(ObjectFit::Fill)
            .opacity(part.alpha)
            .into_any_element()
    };
    let mut layers = vec![part(r.cushion, &set.cushion)];
    if art == CatArt::Away {
        // A few paw prints leading off.
        layers.push(part(at(70., 58., 6., 6.), &set.paw));
        layers.push(part(at(82., 48., 6., 6.), &set.paw));
    }
    layers.push(part(r.tail, &set.tail));
    layers.push(part(r.back_legs, &set.back_legs));
    layers.push(part(r.front_legs, &set.front_legs));
    layers.push(part(r.front_paws, &set.front_paws));
    layers.push(part(r.body, &set.body));
    layers.push(part(r.head, &set.head));
    layers.push(part(r.ear, &set.ear));
    layers.push(part(r.eye, &set.eye));
    div().relative().size(px(size)).children(layers)
}

/// The Cat in `frame` at `size` px square: still when nothing moves, otherwise one loop that
/// runs the idle motion and any glide, re-drawn about 30 times a second.
pub fn animated(p: &Palette, frame: CatFrame, size: f32, id: &str) -> AnyElement {
    animated_with(p, frame, None, size, id)
}

/// [`animated`], with a click's flourish (Biscuit on Today) playing since its instant.
pub fn animated_with(
    p: &Palette,
    frame: CatFrame,
    clicked: Option<(BiscuitClick, Instant)>,
    size: f32,
    id: &str,
) -> AnyElement {
    let now = Instant::now();
    let clicked_at = move |now: Instant| {
        clicked.and_then(|(click, at)| {
            let t = now.saturating_duration_since(at).as_secs_f32()
                / flourish_length(click).as_secs_f32();
            (t < 1.).then_some((click, t))
        })
    };
    let flourish_moves = clicked_at(now).is_some();
    let perk_moves = frame
        .perked_since
        .is_some_and(|at| now.saturating_duration_since(at) < motion::CAT_PERK);
    let (rig_now, gliding) = tweened(&frame, now);
    if !frame.idle.any() && !gliding && !perk_moves && !flourish_moves {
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
                let r = alive(r, &frame, t * cycle);
                let r = match clicked_at(now) {
                    Some((click, t)) => flourish(r, click, t),
                    None => r,
                };
                draw(&p, frame.art, &r, size)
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
            for part in r.parts() {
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
