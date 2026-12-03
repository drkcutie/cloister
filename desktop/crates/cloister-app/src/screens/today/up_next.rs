//! The Up next slot: the dark tile, two tiles wide. Until the Up next ticket fills it with the
//! next Slot and its countdown, it holds today's Begin; after Shutdown Time, what the workday
//! ending means and the way into the Shutdown Ritual.

use cloister_app_model::{RitualLink, TodayPage, View};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::MainView;
use super::tile;
use crate::theme::{depth, space, Palette, Type};
use crate::ui;

pub fn render(view: &View, page: &TodayPage, p: &Palette, cx: &mut Context<MainView>) -> Div {
    let on_deep = p.on_deep;
    let quiet = p.side.ink_2;
    let body = match &page.ended {
        Some(ended) => div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(
                Type::Title
                    .apply(div())
                    .text_color(on_deep)
                    .child(ended.headline),
            )
            .child(
                Type::Body
                    .apply(div())
                    .text_color(quiet)
                    .child(if ended.rest_day {
                        "Work tools and distractions are blocked all day."
                    } else {
                        "Work tools and distractions are blocked until the next Workday Start."
                    }),
            )
            .child(
                Type::Label
                    .apply(div())
                    .text_color(on_deep)
                    .child(ended.next_start_text.clone()),
            ),
        None => div(),
    };
    tile::tile(p)
        .bg(depth(4))
        .text_color(on_deep)
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(
                    Type::Eyebrow
                        .apply(div())
                        .text_color(quiet)
                        .child("UP NEXT"),
                )
                .child(body),
        )
        .children(ritual(page.ritual, p, cx))
        .when(page.ended.is_none() && view.active.is_none(), |d| {
            d.child(
                div().flex().child(ui::press(
                    Button::new("begin")
                        .cursor_pointer()
                        .primary()
                        .bg(on_deep)
                        .text_color(depth(5))
                        .on_hover(MainView::cat_watches(cx))
                        .h(space::TARGET)
                        .px(space::S6)
                        .label("Begin a Deep Session")
                        .on_click(cx.listener(|this, _, window, cx| this.begin(window, cx))),
                )),
            )
        })
}

/// After Shutdown Time: the way into the Shutdown Ritual, or that it's done.
fn ritual(link: Option<RitualLink>, p: &Palette, cx: &mut Context<MainView>) -> Option<Div> {
    Some(match link? {
        RitualLink::Due => div().flex().child(ui::press(
            Button::new("begin-ritual")
                .cursor_pointer()
                .primary()
                .bg(p.on_deep)
                .text_color(depth(5))
                .h(space::TARGET)
                .px(space::S6)
                .label(RitualLink::Due.text())
                .on_click(cx.listener(|this, _, _, cx| this.open_ritual(cx))),
        )),
        RitualLink::Completed => Type::Body
            .apply(div())
            .text_color(p.brass_on_deep)
            .child(RitualLink::Completed.text()),
    })
}
