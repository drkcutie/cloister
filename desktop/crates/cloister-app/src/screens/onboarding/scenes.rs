//! The Learn steps' illustrations (design: `docs/design/52-onboarding-learn.md`). Placeholder
//! art from flat shapes, like the Cat and the Garden pieces. These are illustrated surfaces
//! (ADR 0006): the art colours and round shapes are allowed here, never on controls.

use cloister_app_model::{cat_view, CatScene, Scene};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{Sizable as _, Size as KitSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{depth, radius, space, Palette, Type};
use crate::ui;

const WIDTH: f32 = 480.;
const HEIGHT: f32 = 340.;

/// The scene for a Learn step. `site` is one of the sites you ticked in the opener.
pub fn scene(p: &Palette, scene: Scene, site: &str) -> Div {
    let frame = div()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .flex_none()
        .rounded(radius::CARD)
        .overflow_hidden();
    match scene {
        Scene::SiteBlocked => frame.child(site_blocked(p, site)),
        Scene::SlotStartsItself => frame.child(slot_starts_itself(p)),
        Scene::RitualClosesWorkTools => frame.child(ritual_closes_work_tools()),
        Scene::GardenGrows => frame.child(garden_grows(p)),
    }
}

/// A browser window failing to load your site.
fn site_blocked(p: &Palette, site: &str) -> Div {
    let dot = |c: Hsla| div().size(px(10.)).rounded_full().bg(c);
    let chrome = div()
        .flex()
        .items_center()
        .gap(space::S3)
        .px(space::S4)
        .h(px(44.))
        .border_b_1()
        .border_color(p.line)
        .child(
            div()
                .flex()
                .gap(px(6.))
                .child(dot(p.line))
                .child(dot(p.line))
                .child(dot(p.line)),
        )
        .child(
            Type::Label
                .apply(div())
                .flex_1()
                .px(space::S3)
                .py(px(2.))
                .bg(p.sunk)
                .rounded(radius::CONTROL)
                .text_color(p.ink_2)
                .child(site.to_string()),
        );
    let page = div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space::S4)
        .child(
            Type::Heading
                .apply(div())
                .text_color(p.ink_2)
                .child("This site can't be reached"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(space::S2)
                .child(
                    div()
                        .size(px(20.))
                        .rounded(radius::CONTROL)
                        .bg(depth(4))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(p.on_deep)
                        .text_size(px(13.))
                        .child("✓"),
                )
                .child(
                    Type::Label
                        .apply(div())
                        .text_color(p.ink)
                        .child("Blocked by Cloister"),
                ),
        );
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .rounded(radius::CARD)
        .child(chrome)
        .child(page)
}

/// A Day Plan column whose deep Slot is starting its Deep Session.
fn slot_starts_itself(p: &Palette) -> Div {
    let slot = |time: &str, label: &str, deep: bool, height: f32| {
        div()
            .flex()
            .gap(space::S4)
            .child(
                Type::Figure(13.)
                    .apply(div())
                    .w(px(48.))
                    .text_color(p.ink_2)
                    .child(time.to_string()),
            )
            .child(
                Type::Label
                    .apply(div())
                    .flex_1()
                    .h(px(height))
                    .px(space::S3)
                    .py(space::S2)
                    .rounded(radius::CONTROL)
                    .map(|d| {
                        if deep {
                            d.bg(depth(4))
                                .text_color(p.on_deep)
                                .font_weight(FontWeight::SEMIBOLD)
                        } else {
                            d.bg(p.surface)
                                .border_1()
                                .border_color(p.line)
                                .text_color(p.ink_2)
                        }
                    })
                    .child(label.to_string()),
            )
    };
    div()
        .size_full()
        .p(space::S8)
        .flex()
        .flex_col()
        .gap(space::S3)
        .bg(p.ground)
        .child(
            div().flex().justify_end().child(
                Type::Figure(28.)
                    .apply(div())
                    .text_color(p.ink)
                    .child("09:00"),
            ),
        )
        .child(slot("08:30", "Email", false, 36.))
        .child(slot("09:00", "Deep Session starting", true, 120.))
        .child(slot("11:00", "Meetings", false, 48.))
}

/// Night inside the scene: work tools closed, a lamp lit, "Shutdown complete".
fn ritual_closes_work_tools() -> Div {
    let night = Palette::night();
    let tool = |name: &str| {
        Type::Label
            .apply(div())
            .w(px(88.))
            .h(px(64.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(night.line)
            .bg(night.surface)
            .text_color(night.ink_3)
            .opacity(0.5)
            .child(name.to_string())
    };
    let lamp = div()
        .flex()
        .flex_col()
        .items_center()
        .child(div().size(px(18.)).rounded_full().bg(night.art.flame))
        .child(div().w(px(4.)).h(px(56.)).bg(night.art.lamp_post));
    div()
        .size_full()
        .bg(night.ground)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space::S8)
        .child(
            div()
                .flex()
                .items_end()
                .gap(space::S6)
                .child(
                    div()
                        .flex()
                        .gap(space::S3)
                        .child(tool("Mail"))
                        .child(tool("Chat"))
                        .child(tool("Code")),
                )
                .child(lamp),
        )
        .child(
            Type::Title
                .apply(div())
                .text_color(night.ink)
                .child("Shutdown complete"),
        )
}

/// A few Garden pieces on stone, and the Cat beside them.
fn garden_grows(p: &Palette) -> Div {
    let tile = |kind: &str| {
        div()
            .relative()
            .size(px(96.))
            .flex_none()
            .children(crate::screens::garden::piece_art(p, false, kind))
    };
    let cat = cat_view(CatScene::Garden, &cloister_sync::Cat::default());
    div()
        .size_full()
        .bg(p.art.sky)
        .flex()
        .flex_col()
        .justify_end()
        .child(
            div()
                .flex()
                .items_end()
                .justify_center()
                .gap(space::S2)
                .pb(space::S4)
                .child(tile("herb_bed"))
                .child(tile("lantern"))
                .child(tile("bench"))
                .child(crate::cat::figure(p, &cat, 96., "learn-garden")),
        )
        .child(div().h(px(28.)).bg(p.art.stone))
}

/// Try it's picture (design: `docs/design/54-onboarding-try-it.md`): Learn's browser window,
/// live. The address bar holds the site that opened; before the Block the page is empty; during
/// it the page can't be reached and the "Blocked by Cloister" square fills with a ✓ once the
/// enforcer confirms. Under the chrome a gpui-kit `Progress` drains over the minute (`left`, 1
/// to 0).
pub fn try_it_browser(p: &Palette, site: &str, started: bool, confirmed: bool, left: f32) -> Div {
    let dot = |c: Hsla| div().size(px(10.)).rounded_full().bg(c);
    let chrome = div()
        .flex()
        .items_center()
        .gap(space::S3)
        .px(space::S4)
        .h(px(44.))
        .child(
            div()
                .flex()
                .gap(px(6.))
                .child(dot(p.line))
                .child(dot(p.line))
                .child(dot(p.line)),
        )
        .child(
            Type::Label
                .apply(div())
                .flex_1()
                .px(space::S3)
                .py(px(2.))
                .bg(p.sunk)
                .rounded(radius::CONTROL)
                .text_color(p.ink_2)
                .child(site.to_string()),
        );
    let minute = Progress::new("try-it-minute")
        .with_size(KitSize::Size(px(3.)))
        .rounded(radius::NONE)
        .color(depth(4))
        .value(left * 100.);
    let square = div()
        .size(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .map(|d| {
            if confirmed {
                d.bg(depth(4)).child(ui::fade_in(
                    "try-it-tick",
                    Type::Body
                        .apply(div())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.on_deep)
                        .child("✓"),
                ))
            } else {
                d.border_2().border_color(p.ink_3)
            }
        });
    let page = div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space::S4)
        .when(started, |d| {
            d.child(
                Type::Heading
                    .apply(div())
                    .text_color(p.ink_2)
                    .child("This site can't be reached"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(square)
                    .child(
                        Type::Label
                            .apply(div())
                            .text_color(if confirmed { p.ink } else { p.ink_2 })
                            .child("Blocked by Cloister"),
                    ),
            )
        });
    div()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .flex_none()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .rounded(radius::CARD)
        .child(chrome)
        .child(if started {
            div().child(minute)
        } else {
            div().h(px(1.)).bg(p.line)
        })
        .child(page)
}
