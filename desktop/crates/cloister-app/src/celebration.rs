//! The celebration layer (ADR 0006): over the ended, Garden and Weekly Review screens and the
//! ritual kiosk, it plays the one celebration the model says is owed ([`Celebrations`]) with
//! warm words, and announces itself to screen readers. One click or one key dismisses it.
//! Under reduce-motion every celebration is a simple fade.
//!
//! The art is placeholder (the piece kit and the Cat, keyed by id and pose). This is an
//! illustrated surface, so tone is allowed here; the controls stay flat.
//!
//! [`Celebrations`]: cloister_app_model::Celebrations

use std::time::Duration;

use cloister_app_model::{Celebration, CelebrationKind, Motion};
use gpui_kit::*;

use crate::theme::{depth, motion, radius, space, Palette, Type};

const TILE: f32 = 112.;

fn eyebrow(kind: CelebrationKind) -> &'static str {
    match kind {
        CelebrationKind::DeepSessionEnded => "Deep Session ended",
        CelebrationKind::MilestoneReached => "Milestone reached",
        CelebrationKind::ShutdownComplete => "Shutdown complete",
        CelebrationKind::WeeklyReview => "Weekly Review",
    }
}

/// Item `i` of `n` arriving in turn: its own progress within the whole animation's `t`.
fn staggered(t: f32, i: usize, n: usize, each: Duration, gap: Duration) -> f32 {
    let total = each.as_secs_f32() + gap.as_secs_f32() * n.saturating_sub(1) as f32;
    let start = gap.as_secs_f32() * i as f32;
    ((t * total - start) / each.as_secs_f32()).clamp(0., 1.)
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t).powi(5)
}

/// One element arriving: settling down into place in full motion, or fading in.
fn arrive(
    el: Div,
    id: String,
    motion: Motion,
    i: usize,
    n: usize,
    each: Duration,
    gap: Duration,
) -> AnyElement {
    let full = motion == Motion::Full;
    let (each, gap) = if full {
        (each, gap)
    } else {
        (motion::FADE, Duration::ZERO)
    };
    let total = each + gap * n.saturating_sub(1) as u32;
    el.relative()
        .with_animation(
            SharedString::from(id),
            Animation::new(total),
            move |el, t| {
                let local = ease_out(staggered(t, i, n, each, gap));
                let el = el.opacity(local);
                if full {
                    el.top(px(-28. * (1. - local)))
                } else {
                    el
                }
            },
        )
        .into_any_element()
}

/// A lamp of the Garden, lit (or not yet).
fn lamp(p: &Palette, lit: f32) -> Div {
    let stone = p.art.lamp_post;
    div()
        .relative()
        .w(px(36.))
        .h(px(96.))
        .child(
            div()
                .absolute()
                .left(px(16.))
                .top(px(30.))
                .w(px(4.))
                .h(px(66.))
                .bg(stone),
        )
        .child(
            div()
                .absolute()
                .left(px(6.))
                .top(px(8.))
                .w(px(24.))
                .h(px(24.))
                .bg(stone),
        )
        .child(
            div()
                .absolute()
                .left(px(10.))
                .top(px(12.))
                .w(px(16.))
                .h(px(16.))
                .bg(p.brass_on_deep)
                .opacity(0.15 + 0.85 * lit),
        )
}

/// The lamps lighting one after another.
fn lamps(p: &Palette, motion: Motion) -> AnyElement {
    const N: usize = 4;
    let full = motion == Motion::Full;
    let (each, gap) = if full {
        (motion::LAMP_LIGHTS, motion::LAMP_STAGGER)
    } else {
        (motion::FADE, Duration::ZERO)
    };
    let total = each + gap * (N as u32 - 1);
    let palette = *p;
    div()
        .flex()
        .gap(space::S6)
        .children((0..N).map(|_| lamp(p, 0.)))
        .with_animation("lamps", Animation::new(total), move |_, t| {
            div()
                .flex()
                .gap(space::S6)
                .children((0..N).map(|i| lamp(&palette, ease_out(staggered(t, i, N, each, gap)))))
        })
        .into_any_element()
}

/// The layer for `celebration`, with the Cat as the screen has it. The caller makes it
/// dismissable (a click, a key) and gives it focus so screen readers announce it.
/// `cat` is the Cat as the screen draws it (`cat::companion`, so it can wake or curl up).
pub fn layer(
    p: &Palette,
    night: bool,
    celebration: &Celebration,
    cat: AnyElement,
) -> Stateful<Div> {
    let kind = celebration.kind;
    let m = celebration.motion;
    let n = celebration.pieces.len();
    let (each, gap) = match kind {
        CelebrationKind::MilestoneReached => (motion::MILESTONE, Duration::ZERO),
        CelebrationKind::WeeklyReview => (motion::LOOK_BACK, motion::LOOK_BACK),
        _ => (motion::PIECE_SETTLES, motion::LAMP_STAGGER),
    };
    let size = if kind == CelebrationKind::MilestoneReached {
        TILE * 1.5
    } else {
        TILE
    };
    let pieces = celebration.pieces.iter().enumerate().map(|(i, piece)| {
        let tile = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::S2)
            .child(
                div()
                    .size(px(size))
                    .relative()
                    .bg(p.sunk)
                    .border_1()
                    .border_color(p.brass)
                    .rounded(radius::CONTROL)
                    .children(
                        crate::screens::garden::piece_art(p, night, &piece.kind)
                            .into_iter()
                            .map(|part| part.ml(px((size - 96.) / 2.)).mt(px((size - 96.) / 2.))),
                    ),
            )
            .child(
                Type::Label
                    .apply(div())
                    .text_color(p.ink)
                    .child(piece.label.clone()),
            );
        arrive(tile, format!("piece-{}", piece.id), m, i, n, each, gap)
    });
    let scene = div()
        .flex()
        .items_end()
        .justify_center()
        .gap(space::S6)
        .children(pieces)
        .children((kind == CelebrationKind::ShutdownComplete).then(|| lamps(p, m)))
        .child(cat);
    let panel = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(space::S6)
        .px(space::S12)
        .py(px(48.))
        .max_w(px(760.))
        .bg(if night { depth(5) } else { p.surface })
        .border_1()
        .border_color(p.brass)
        .rounded(radius::CARD)
        .child(
            Type::Eyebrow
                .apply(div())
                .text_color(p.brass)
                .child(eyebrow(kind).to_uppercase()),
        )
        .child(scene)
        .child(
            Type::Display
                .apply(div())
                .text_color(p.ink)
                .text_center()
                .child(celebration.headline.clone()),
        )
        .child(
            Type::Body
                .apply(div())
                .text_color(p.ink_2)
                .text_center()
                .child(celebration.words.clone()),
        )
        .child(
            Type::Label
                .apply(div())
                .font_weight(FontWeight::NORMAL)
                .text_color(p.ink_3)
                .child("Click or press any key to continue."),
        );
    let mut scrim = p.ground;
    scrim.a = 0.94;
    div()
        .id("celebration")
        .role(Role::Alert)
        .aria_label(celebration.announcement.clone())
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(scrim)
        .cursor_pointer()
        .child(arrive(
            panel,
            "celebration-panel".into(),
            Motion::Fade,
            0,
            1,
            motion::FADE,
            Duration::ZERO,
        ))
}
