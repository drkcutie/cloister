//! The Set up steps' right pane: a mirror of what you are setting, drawn live (design:
//! `docs/design/53-onboarding-set-up.md`). Hand-drawn because they are pictures, not controls:
//! no gpui-kit component draws two Devices, a week or the Cat (ADR 0006 surfaces).

use cloister_app_model::{cat_view, day_name, CatScene, ServiceStatus, WorkdaysForm};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{depth, ink_on_depth, radius, space, Palette, Type};
use crate::ui;

/// Sign-in: the same Block on this computer and on your phone.
pub fn devices(p: &Palette) -> Div {
    let band = |width: f32| {
        Type::Label
            .apply(div())
            .w(px(width))
            .px(space::S3)
            .py(space::S2)
            .bg(depth(4))
            .text_color(p.on_deep)
            .child("Block · 25 min")
    };
    let screen = |w: f32, h: f32, band_w: f32| {
        div()
            .w(px(w))
            .h(px(h))
            .flex_none()
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .rounded(radius::CARD)
            .flex()
            .items_center()
            .justify_center()
            .child(band(band_w))
    };
    let device = |screen: Div, name: &'static str| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::S3)
            .child(screen)
            .child(Type::Label.apply(div()).text_color(p.ink_2).child(name))
    };
    div()
        .flex()
        .items_center()
        .child(device(screen(280., 180., 200.), "This computer"))
        .child(div().w(space::S12).h(px(1.)).bg(p.line).mb(space::S8))
        .child(device(screen(96., 180., 80.), "Your phone"))
}

/// The Service: an empty square while waiting, filled with a ✓ the moment it runs.
pub fn service(p: &Palette, status: ServiceStatus) -> Div {
    let running = status == ServiceStatus::Running;
    let square = div()
        .size(px(96.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .map(|d| {
            if running {
                d.bg(depth(4)).child(ui::fade_in(
                    "service-tick",
                    Type::Figure(56.)
                        .apply(div())
                        .text_color(p.on_deep)
                        .child("✓"),
                ))
            } else {
                d.border_2().border_color(p.ink_3)
            }
        });
    let words = match status {
        ServiceStatus::Running => Type::Heading
            .apply(div())
            .text_color(p.ink)
            .child("The Service is running"),
        ServiceStatus::Installing => Type::Label
            .apply(div())
            .text_color(p.ink_2)
            .child("Installing. Answer the administrator prompt."),
        ServiceStatus::Waiting => Type::Label
            .apply(div())
            .text_color(p.ink_2)
            .child("Waiting for the Service"),
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(space::S6)
        .child(square)
        .child(words)
}

/// Workdays: the week, 06:00 at the top to midnight at the bottom. Work is `depth(2)`, Evening
/// Lockdown and Rest Days `depth(5)`. Redrawn on every key.
pub fn week(p: &Palette, form: &WorkdaysForm) -> Div {
    const HEIGHT: f32 = 240.;
    const FROM: f32 = 6. * 60.;
    const SPAN: f32 = 24. * 60. - FROM;
    let y = |minutes: u32| ((minutes as f32 - FROM).clamp(0., SPAN) / SPAN) * HEIGHT;
    let times = form.times();
    let column = |day: u8| {
        let workday = form.workdays.contains(&day);
        let body = div()
            .w(px(44.))
            .h(px(HEIGHT))
            .relative()
            .overflow_hidden()
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .rounded(radius::CONTROL);
        let body = match (workday, times) {
            (true, Some((start, shutdown))) => body
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(y(start)))
                        .h(px(y(shutdown) - y(start)))
                        .bg(depth(2)),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(y(shutdown)))
                        .bottom_0()
                        .bg(depth(5)),
                ),
            // Times half typed: the day stays plain until they read.
            (true, None) => body,
            (false, _) => body
                .bg(depth(5))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Type::Label
                        .apply(div())
                        .text_color(ink_on_depth(5, p))
                        .child("Rest"),
                ),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::S2)
            .child(
                Type::Label
                    .apply(div())
                    .text_color(if workday { p.ink } else { p.ink_2 })
                    .child(day_name(day)),
            )
            .child(body)
    };
    div().flex().gap(space::S2).children((1..=7u8).map(column))
}

/// Your Cat, called what you typed.
pub fn cat(p: &Palette, typed: &str) -> Div {
    let mut cat = cloister_sync::Cat::default();
    let typed = typed.trim();
    if !typed.is_empty() {
        cat.name = Some(typed.to_string());
    }
    let view = cat_view(CatScene::Ended, &cat);
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(space::S6)
        .child(
            div()
                .size(px(160.))
                .child(crate::cat::figure(p, &view, 160., "onboarding")),
        )
        .child(if typed.is_empty() {
            Type::Title
                .apply(div())
                .text_color(p.ink_3)
                .child("Unnamed, for now")
        } else {
            Type::Title
                .apply(div())
                .text_color(p.ink)
                .child(typed.to_string())
        })
}
