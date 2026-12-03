//! What every tile on Today is built from: the tile itself, standing on the soft lift
//! (ADR 0009), and the ⓘ beside a term, which shows the term's plain meaning on hover.

use std::time::Duration;

use cloister_app_model::{IconWeight, Info};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::*;

use crate::icons::Phosphor;
use crate::theme::{radius, space, Palette, Type};

/// How long the pointer rests on an ⓘ before its meaning shows (doc 59, R5 Q3). Moving on to
/// another ⓘ within gpui-base's grace period shows the next one at once.
const INFO_DELAY: Duration = Duration::from_millis(300);

/// The soft lift a tile stands on: a faint, wide shadow in the ink's hue, never hard or
/// coloured (ADR 0009).
pub fn lift() -> Vec<BoxShadow> {
    let ink = |alpha| hsla(197. / 360., 0.93, 0.11, alpha);
    vec![
        BoxShadow {
            color: ink(0.04),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: ink(0.06),
            offset: point(px(0.), px(8.)),
            blur_radius: px(24.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

/// A tile: the surface tone on the soft lift, card corners, an even 20 px inside. Its
/// content never makes the page scroll: a list inside scrolls in the tile.
pub fn tile(p: &Palette) -> Div {
    div()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .p(px(20.))
        .bg(p.surface)
        .rounded(radius::CARD)
        .shadow(lift())
        .overflow_hidden()
}

/// A tile's title: a small label, with the ⓘ after it when the term has one.
pub fn title(id: &'static str, text: &str, info: Option<Info>, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(space::S1)
        .child(
            Type::Eyebrow
                .apply(div())
                .text_color(p.ink_3)
                .child(text.to_uppercase()),
        )
        .children(info.map(|info| self::info(id, info, p)))
}

/// The ⓘ: Phosphor's `info` in `ink_3`, darkening to ink on hover, with the term's meaning in a
/// gpui-kit tooltip after [`INFO_DELAY`].
pub fn info(id: &'static str, info: Info, p: &Palette) -> Button {
    Button::new(id)
        .text()
        .xsmall()
        .text_color(p.ink_3)
        .icon(
            Icon::new(Phosphor(
                cloister_app_model::Icon::Info,
                IconWeight::Regular,
            ))
            .size_4(),
        )
        .accessibility_label(info.text())
        .tooltip(info.text())
        .tooltip_show_delay(INFO_DELAY)
}

/// A place laid out for a tile that its own ticket fills (Loose Ends, Biscuit, the graph).
pub fn reserved(p: &Palette) -> Div {
    tile(p)
}
