//! The plan tile, Today's tall column: the plan's heading, its Slots (scrolling inside the
//! tile when they don't fit) or, when there are none, the dachshund curious at a blank page,
//! and for today's plan the way to edit it. No check circles: a done Slot is only quieter.
//!
//! An empty plan offers no button of its own: Up next already offers "Plan today" beside
//! Begin whenever this tile is empty and editable.

use cloister_app_model::{PlanView, SlotProgress, SlotRow};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::{day_plan::Day, MainView};
use super::tile;
use crate::dachshund;
use crate::theme::{depth, ink_on_depth, radius, space, today, Palette, Type};

/// An empty plan's line: about 34 characters, a short centred paragraph.
const EMPTY_MEASURE: Pixels = px(280.);

pub fn render(plan: &PlanView, p: &Palette, cx: &mut Context<MainView>) -> Div {
    let editable = plan.editable;
    let empty = plan.empty.clone();
    let heading = div()
        .flex_none()
        .flex()
        .items_baseline()
        .justify_between()
        .pb(space::S3)
        .child(Type::Heading.apply(div()).child(plan.heading.clone()))
        .when(editable && empty.is_none(), |d| {
            d.child(Button::new("edit-plan").link().label("Edit").on_click(
                cx.listener(|this, _, window, cx| this.edit_plan(Day::Today, window, cx)),
            ))
        });
    tile::tile(p)
        .child(heading)
        .when(!plan.slots.is_empty(), |d| {
            d.child(
                div()
                    .id("plan-slots")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(plan.slots.iter().map(|s| slot_row(s, p))),
            )
        })
        .children(empty.map(|empty| {
            // The dachshund curious at a blank page: the tile's free height, everything on its
            // middle, the dog tilting their head once as it arrives.
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .pb(space::S8)
                .child(dachshund::clip("plan-empty-dog", &dachshund::CURIOUS))
                .child(
                    Type::Headline
                        .apply(div())
                        .mt(space::S6)
                        .text_color(p.ink)
                        .text_center()
                        .child(empty.question),
                )
                .child(
                    Type::Body
                        .apply(div())
                        .mt(space::S3)
                        .max_w(EMPTY_MEASURE)
                        .text_color(p.ink_2)
                        .text_center()
                        .child(empty.line),
                )
        }))
}

/// One Slot: its time, its label (and a deep Slot's note), and the Deep tag. Rows sit on
/// hairlines; the one under way is set on the depth tint.
fn slot_row(s: &SlotRow, p: &Palette) -> Div {
    let done = s.progress == SlotProgress::Done;
    let under_way = s.progress == SlotProgress::UnderWay;
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(space::S3)
        .py(today::SLOT_ROW_PAD)
        .px(space::S2)
        .border_t_1()
        .border_color(p.line)
        .when(under_way, |d| d.bg(depth(1)).rounded(radius::CONTROL))
        .child(
            Type::Figure(today::SMALL_FIGURE)
                .apply(div())
                .w(today::SLOT_TIME)
                .flex_none()
                .text_color(if done { p.ink_3 } else { p.ink_2 })
                .child(s.time.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    Type::BodySmall
                        .apply(div())
                        .text_color(if done { p.ink_3 } else { p.ink })
                        .truncate()
                        .child(s.label.clone()),
                )
                .children(s.note.clone().map(|note| {
                    Type::Caption
                        .apply(div())
                        .text_color(p.ink_3)
                        .truncate()
                        .child(note)
                })),
        )
        .when(s.deep, |d| d.child(deep_tag(done, p)))
}

fn deep_tag(done: bool, p: &Palette) -> Div {
    Type::Tag
        .apply(div())
        .flex_none()
        .h(today::TAG)
        .px(space::S2)
        .rounded(radius::SMALL)
        .bg(depth(4))
        .text_color(ink_on_depth(4, p))
        .when(done, |d| d.opacity(0.5))
        .child("Deep")
}
