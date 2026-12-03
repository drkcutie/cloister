//! Today's header, one line (doc 59, R9): "Thursday 3 December" beside the day line, and under
//! the line's end "Shutdown Time ⓘ 17:00 · in 2h 15m". After Shutdown Time and on Rest Days a
//! tag after the date names the day.

use cloister_app_model::{Arrive, PlanView, SlotProgress, TodayPage};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{motion, tile};
use crate::theme::{depth, radius, space, today, Palette, Type};
use crate::ui;

pub fn render(page: &TodayPage, p: &Palette) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(space::S8)
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(space::S3)
                .child(
                    Type::Title
                        .apply(div())
                        .whitespace_nowrap()
                        .child(page.title.clone()),
                )
                .children(page.tag.map(|tag| ui::tag(p, tag))),
        )
        .child(day_line(page, p))
}

/// The day as one band from its start to its end: deep Slots in depth, others in the line
/// colour, and a tick for now. Under its start the day's start; under its end the Shutdown
/// countdown, or the day's end once there's nothing to count down to.
fn day_line(page: &TodayPage, p: &Palette) -> Div {
    let plan = &page.plan;
    let end = match &page.shutdown {
        Some(shutdown) => div()
            .flex()
            .items_center()
            .gap(space::S1)
            .child(
                Type::Label
                    .apply(div())
                    .text_color(p.ink_2)
                    .child(shutdown.term),
            )
            .children(
                shutdown
                    .info
                    .map(|info| tile::info("info-shutdown", info, p)),
            )
            .child(
                Type::Figure(today::SHUTDOWN_FIGURE)
                    .apply(div())
                    .text_color(p.ink)
                    .child(shutdown.at.clone()),
            )
            .child(
                Type::Label
                    .apply(div())
                    .text_color(p.ink_2)
                    .child(format!("· {}", shutdown.left)),
            )
            .children(
                shutdown
                    .note
                    .map(|note| Type::Label.apply(div()).text_color(p.ink_3).child(note)),
            ),
        None => figure_label(&plan.ends, p),
    };
    div()
        .flex_1()
        .min_w_0()
        .pt(today::DAY_LINE_DROP)
        .flex()
        .flex_col()
        .gap(space::S2)
        .child(band(plan, p))
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(figure_label(&plan.starts, p))
                .child(end),
        )
}

/// On arrival each Slot draws from its start to its end, left to right (#68); the now tick is
/// where the app model says, gliding after a jump.
fn band(plan: &PlanView, p: &Palette) -> Div {
    let segments = plan.slots.iter().enumerate().map(|(k, s)| {
        let (from, to) = s.span;
        let width = (to - from).max(0.0);
        let segment = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(relative(from))
            .w(relative(width))
            .bg(if s.deep { depth(4) } else { p.line })
            .when(s.progress == SlotProgress::Done, |d| d.opacity(0.55));
        motion::arrive(
            SharedString::from(format!("day-line-{k}")),
            Arrive::Segment(k),
            segment,
            move |el, t| el.w(relative(width * t)),
        )
    });
    let now = plan.now_at.map(|at| {
        div()
            .absolute()
            .top(-today::NOW_TICK_OVER)
            .h(today::NOW_TICK_HEIGHT)
            .w(today::NOW_TICK_WIDTH)
            .left(relative(at))
            .bg(depth(3))
    });
    div()
        .relative()
        .h(today::DAY_LINE)
        .w_full()
        .bg(p.sunk)
        .rounded(radius::NONE)
        .children(segments)
        .children(now)
}

fn figure_label(text: &str, p: &Palette) -> Div {
    Type::Figure(today::SMALL_FIGURE)
        .apply(div())
        .text_color(p.ink_3)
        .child(text.to_string())
}
