//! The Up next tile: the dark tile, two tiles wide, answering "what now?" (doc 59). The next
//! deep Slot with its countdown and Begin; else the next Slot of any kind; else Shutdown Time
//! and a quieter Begin; else Plan today. After Shutdown Time, on Rest Days and before Workday
//! Start (R11 Q5): the way into the Shutdown Ritual while it's due, else when work starts again
//! ("Tomorrow at 9:00 AM"), with no Begin.

use cloister_app_model::{RitualLink, TodayPage, UpNext, View};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::{day_plan::Day, MainView};
use super::tile;
use crate::theme::{depth, radius, space, Palette, Type};
use crate::ui;

pub fn render(view: &View, page: &TodayPage, p: &Palette, cx: &mut Context<MainView>) -> Div {
    let quiet = p.side.ink_2;
    let next = &page.up_next;
    let (body, actions) = if view.active.is_some() {
        (div(), None)
    } else if next.opens_ritual() {
        (what(next, p), Some(ritual_button(p, cx)))
    } else if next.offers_begin() {
        (what(next, p), Some(actions(next, p, cx)))
    } else {
        (what(next, p), None)
    };
    let eyebrow = eyebrow(matches!(next, UpNext::DeepSlot { .. }), p);
    tile::tile(p)
        .bg(depth(4))
        .text_color(p.on_deep)
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(eyebrow)
                .child(body),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S3)
                .children(countdown(next, quiet, p))
                .children(actions)
                .children(completed(page, p)),
        )
}

/// "UP NEXT", with the Deep tag when it's a deep Slot.
fn eyebrow(deep: bool, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(space::S2)
        .child(
            Type::Eyebrow
                .apply(div())
                .text_color(p.side.ink_2)
                .child("UP NEXT"),
        )
        .when(deep, |d| {
            d.child(
                Type::Label
                    .apply(div())
                    .h(px(20.))
                    .px(space::S2)
                    .rounded(radius::SMALL)
                    .bg(p.brass_on_deep)
                    .text_color(depth(5))
                    .text_size(px(11.))
                    .child("Deep"),
            )
        })
}

/// The tile's main line, large, and under a deep Slot its time.
fn what(next: &UpNext, p: &Palette) -> Div {
    let line = Type::Title
        .apply(div())
        .text_size(px(32.))
        .line_height(px(36.))
        .text_color(p.on_deep)
        .line_clamp(2)
        .child(next.text().to_string());
    div()
        .flex()
        .flex_col()
        .gap(space::S1)
        .child(line)
        .children(match next {
            UpNext::DeepSlot { time, .. } => Some(
                Type::Figure(14.)
                    .apply(div())
                    .text_color(p.side.ink_2)
                    .child(time.clone()),
            ),
            _ => None,
        })
}

/// "1h 42m until it starts on its own": the deep Slot's countdown, a duration in brass.
fn countdown(next: &UpNext, quiet: Hsla, p: &Palette) -> Option<Div> {
    let UpNext::DeepSlot { countdown, .. } = next else {
        return None;
    };
    Some(
        div()
            .flex()
            .items_baseline()
            .gap(space::S2)
            .child(
                Type::Figure(40.)
                    .apply(div())
                    .text_color(p.brass_on_deep)
                    .child(countdown.clone()),
            )
            .child(
                Type::Body
                    .apply(div())
                    .text_color(quiet)
                    .child(UpNext::UNTIL),
            ),
    )
}

/// Begin, and Plan today when nothing is planned. Begin is quieter with nothing left, and
/// beside Plan today.
fn actions(next: &UpNext, p: &Palette, cx: &mut Context<MainView>) -> Div {
    let begin = Button::new("begin")
        .cursor_pointer()
        .on_hover(MainView::cat_watches(cx))
        .h(space::TARGET)
        .px(space::S6)
        .label(next.begin())
        .on_click(cx.listener(|this, _, window, cx| this.begin(window, cx)));
    let begin = if next.quiet_begin() {
        quiet_button(begin, p, cx)
    } else {
        loud_button(begin, p)
    };
    div()
        .flex()
        .items_center()
        .gap(space::S3)
        .when(next.plan_today(), |d| {
            d.child(ui::press(loud_button(
                Button::new("up-next-plan-today")
                    .cursor_pointer()
                    .h(space::TARGET)
                    .px(space::S6)
                    .label("Plan today")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.edit_plan(Day::Today, window, cx)),
                    ),
                p,
            )))
        })
        .child(ui::press(begin))
}

/// The tile's main button: the light fill on the dark tile.
fn loud_button(b: Button, p: &Palette) -> Button {
    b.primary().bg(p.on_deep).text_color(depth(5))
}

/// A quieter button on the dark tile: a hairline, the next depth up on hover.
fn quiet_button(b: Button, p: &Palette, cx: &App) -> Button {
    b.custom(
        ButtonCustomVariant::new(cx)
            .foreground(p.on_deep)
            .hover(depth(3))
            .active(depth(5)),
    )
    .rounded(radius::CONTROL)
    .border_1()
    .border_color(p.side.ink_2)
    .text_color(p.on_deep)
}

/// While the Shutdown Ritual is due: the way into it, in the tile's main button.
fn ritual_button(p: &Palette, cx: &mut Context<MainView>) -> Div {
    div().flex().child(ui::press(loud_button(
        Button::new("begin-ritual")
            .cursor_pointer()
            .h(space::TARGET)
            .px(space::S6)
            .label("Open the ritual")
            .on_click(cx.listener(|this, _, _, cx| this.open_ritual(cx))),
        p,
    )))
}

/// Under the next Workday Start, once tonight's ritual is done: "Shutdown complete." in brass.
fn completed(page: &TodayPage, p: &Palette) -> Option<Div> {
    (matches!(page.up_next, UpNext::WorkdayStart { .. })
        && page.ritual == Some(RitualLink::Completed))
    .then(|| {
        Type::Body
            .apply(div())
            .text_color(p.brass_on_deep)
            .child(RitualLink::Completed.text())
    })
}
