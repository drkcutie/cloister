//! A Friend's Garden, opened from their name on the Cloister screen while they share it: their
//! Garden alone on the screen, only to look at. Nothing here ranks it, counts it against
//! yours or puts it beside anyone else's (ADR 0006). The page logic is in cloister-app-model
//! ([`FriendGarden`]); the art is the Garden screen's.
//!
//! [`FriendGarden`]: cloister_app_model::FriendGarden

use cloister_app_model::FriendGarden;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::garden::{label, scene};
use super::MainView;
use crate::theme::{radius, space, PaletteExt, Type};
use crate::ui;

pub fn render(this: &mut MainView, friend: &FriendGarden, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let state = this.cloister.read(cx);
    let zone = state.today().zone();
    let night = state.night();
    let back = Type::Body
        .apply(div())
        .id("back-to-cloister")
        .h(space::TARGET)
        .px(space::S6)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .border_1()
        .border_color(p.ink)
        .cursor_pointer()
        .child("Back to the cloister")
        .on_click(cx.listener(|this, _, _, cx| {
            this.friend_garden = None;
            cx.notify();
        }));
    let column = div()
        .px(space::S12)
        .py(px(44.))
        .max_w(px(960.))
        .w_full()
        .mx_auto()
        .flex()
        .flex_col()
        .gap(px(28.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(ui::eyebrow(&p, "Cloister"))
                .child(
                    Type::Display
                        .apply(div())
                        .text_size(px(48.))
                        .line_height(px(52.))
                        .child(friend.title()),
                ),
        )
        .children(friend.notice.as_ref().map(|n| ui::notice_arriving(&p, n)));
    let Some(page) = friend.page(&zone) else {
        return column.child(div().flex().child(back));
    };
    column
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(label(&p, friend.line()))
                .child(Type::Body.apply(div()).child(page.summary.clone()))
                .children(page.this_week.clone().map(|w| label(&p, w))),
        )
        .child(scene(&p, night, &page.pieces))
        .when(!page.milestones.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(ui::eyebrow(&p, "Milestones"))
                    .children(page.milestones.iter().map(|m| label(&p, m.clone()))),
            )
        })
        .child(div().flex().child(back))
}
