//! Onboarding's buttons: gpui-kit `Button`s, styled to Cloister (design:
//! `docs/design/53-onboarding-set-up.md`). Cut corners, tone and a 1 px line, no shadow.

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{depth, radius, space, Palette, Type};
use crate::ui::{self, Press};

fn words(label: impl Into<SharedString>, color: Hsla) -> Div {
    Type::Body
        .apply(div())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(15.))
        .text_color(color)
        .child(label.into())
}

/// The way on: an `accent` fill with `on_deep` words; `sunk` and `ink_3` while it can't be
/// pressed.
pub fn primary(
    p: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Press {
    let variant = ButtonCustomVariant::new(cx)
        .color(p.accent)
        .foreground(p.on_deep)
        .hover(depth(3))
        .active(depth(5));
    ui::press(
        Button::new(id)
            .custom(variant)
            .disabled(!enabled)
            .h(space::TARGET)
            .px(space::S6)
            .rounded(radius::CONTROL)
            .map(|b| {
                if enabled {
                    b.bg(p.accent).cursor_pointer()
                } else {
                    b.bg(p.sunk)
                }
            })
            .child(words(label, if enabled { p.on_deep } else { p.ink_3 }))
            .on_click(on_click),
    )
    .enabled(enabled)
}

/// A quiet way: a 1 px `ink_3` line, the `sunk` ground on hover.
pub fn quiet(
    p: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Press {
    let variant = ButtonCustomVariant::new(cx)
        .foreground(p.ink)
        .hover(p.sunk)
        .active(depth(1));
    ui::press(
        Button::new(id)
            .custom(variant)
            .h(space::TARGET)
            .px(space::S4)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(p.ink_3)
            .cursor_pointer()
            .child(words(label, p.ink))
            .on_click(on_click),
    )
}

/// One of a row of toggles (the Workdays): on is a `depth(1)` ground with a `depth(4)` line.
pub fn toggle(
    p: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Press {
    let variant = ButtonCustomVariant::new(cx)
        .foreground(p.ink)
        .hover(p.sunk)
        .active(depth(1));
    ui::press(
        Button::new(id)
            .custom(variant)
            .toggled(on)
            .h(space::TARGET)
            .min_w(px(56.))
            .px(space::S3)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(if on { depth(4) } else { p.line })
            .when(on, |b| b.bg(depth(1)))
            .cursor_pointer()
            .child(
                Type::Body
                    .apply(div())
                    .text_color(p.ink)
                    .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .child(label.into()),
            )
            .on_click(on_click),
    )
}
