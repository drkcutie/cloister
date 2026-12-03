//! Today's motion as drawn (doc 59, R6 Q4, "Arrive & change"): the app model's `Arrive` and
//! `TodayMotion` say what moves and how far along it is; this only applies it. GPUI can't scale
//! a box (doc 55, "As built"), so a draw is a growing width, a rise an offset, a fill an
//! opacity. Under the system's reduce-motion setting none of it is drawn: Today is simply there.

use cloister_app_model::{Arrive, FigureFrame};
use gpui_kit::*;

use crate::theme::{motion, Palette, Type};

/// `el` as it arrives: `draw` gets how far along it is, 0 to 1. Plays once while `id` stays
/// the same, and again whenever Today is shown anew.
pub fn arrive(
    id: impl Into<ElementId>,
    at: Arrive,
    el: Div,
    draw: impl Fn(Div, f32) -> Div + 'static,
) -> AnyElement {
    if crate::cat::reduce_motion() {
        return el.into_any_element();
    }
    let total = at.total();
    el.with_animation(id, Animation::new(total), move |el, t| {
        draw(el, at.progress(total.mul_f32(t)))
    })
    .into_any_element()
}

/// A tile (or the header) rising [`motion::RISE`] px as it fades in, `i`th in reading order.
/// `name` tells it from its siblings.
pub fn rise(key: &str, name: &str, i: usize, el: Div) -> AnyElement {
    arrive(
        SharedString::from(format!("{key}-rise-{name}")),
        Arrive::Tile(i),
        el.relative(),
        |el, p| el.opacity(p).top(px(motion::RISE * (1. - p))),
    )
}

/// A figure in `Type::Figure(size)` as `TodayMotion` draws it now: counting, then flashing brass
/// back to `ink`.
pub fn figure(size: f32, frame: FigureFrame, ink: Hsla, p: &Palette) -> Div {
    Type::Figure(size)
        .apply(div())
        .text_color(ink.blend(p.brass.opacity(frame.brass)))
        .child(frame.text)
}
