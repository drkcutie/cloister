//! Today: home (`docs/design/48-today.md`). The date, the day drawn as one line, Deep Hours
//! against Planned Deep Minutes, the plan, and only what's wrong. After Shutdown Time it wears
//! Night: the workday has ended, the next Workday's plan is read-only, and the Shutdown Ritual
//! is one link away. The app model's `TodayPage` decides all of it; this only draws.
//!
//! Buttons and links are gpui-kit `Button`s styled by the theme; the day line is hand-drawn,
//! since no component draws a proportional band of Slots. The Cat keeps company from the
//! sidebar, and perks up at the Begin button.

use cloister_app_model::{
    PlanView, RitualLink, SlotProgress, SlotRow, TodayPage, View, WarningKind,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{day_plan::Day, rating, MainView};
use crate::theme::{depth, ink_on_depth, radius, space, Palette, PaletteExt, Type};
use crate::ui;

pub fn render(
    this: &mut MainView,
    view: &View,
    page: &TodayPage,
    key: &'static str,
    cx: &mut Context<MainView>,
) -> Div {
    let p = cx.palette();
    let notice = this.cloister.read(cx).notice.clone();
    let ended = page.ended.clone();
    let column = div()
        .w_full()
        .max_w(px(760.))
        .mx_auto()
        .px(space::S12)
        .py(px(44.))
        .flex()
        .flex_col()
        .gap(px(28.))
        .children(ended.as_ref().map(|ended| {
            div()
                .flex()
                .flex_col()
                .gap(space::S4)
                .child(if ended.rest_day {
                    div().flex().child(ui::tag(&p, "Rest Day"))
                } else {
                    ui::eyebrow(&p, "Evening Lockdown")
                })
                .child(Type::Display.apply(div()).child(ended.headline))
                .child(
                    Type::Body
                        .apply(div())
                        .text_color(p.ink_2)
                        .child(if ended.rest_day {
                            "Work tools and distractions are blocked all day."
                        } else {
                            "Work tools and distractions are blocked until the next Workday Start."
                        }),
                )
                .child(
                    Type::Heading
                        .apply(div())
                        .child(ended.next_start_text.clone()),
                )
        }))
        .when(ended.is_none(), |d| d.child(header(page, &p)))
        .children(warnings(this, view, page, &p, cx))
        .children(notice.map(|n| {
            div()
                .id("notice")
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cloister.update(cx, |c, cx| c.dismiss_notice(cx));
                }))
                .child(ui::notice(&p, &n))
        }))
        .child(day_line(&page.plan, &p))
        .child(figures(page, &p))
        .child(plan(&page.plan, &p, cx))
        .children(ritual(page.ritual, &p, cx))
        .when(ended.is_none() && view.active.is_none(), |d| {
            d.child(
                div().flex().child(ui::press(
                    Button::new("begin")
                        .cursor_pointer()
                        .primary()
                        .on_hover(MainView::cat_watches(cx))
                        .h(space::TARGET)
                        .px(space::S6)
                        .label("Begin a Deep Session")
                        .on_click(cx.listener(|this, _, window, cx| this.begin(window, cx))),
                )),
            )
        });
    let content = div().w_full().flex().child(column);
    super::sidebar::with_sidebar(this, view, key, super::sidebar::Align::Centre, content, cx)
}

/// The date, the time until Shutdown Time and the Streak.
fn header(page: &TodayPage, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(space::S2)
        .child(
            Type::Display
                .apply(div())
                .text_size(px(48.))
                .line_height(px(52.))
                .child(page.title.clone()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap(space::S6)
                .children(
                    page.shutdown
                        .clone()
                        .map(|line| Type::Body.apply(div()).text_color(p.ink_2).child(line)),
                )
                .children(
                    page.streak
                        .clone()
                        .map(|streak| Type::Label.apply(div()).text_color(p.ink_3).child(streak)),
                ),
        )
}

/// One notice per warning; a Depth Rating owed brings its prompt, so it can be given here.
fn warnings(
    this: &mut MainView,
    view: &View,
    page: &TodayPage,
    p: &Palette,
    cx: &mut Context<MainView>,
) -> Vec<Div> {
    let mut out = vec![];
    for warning in &page.warnings {
        out.push(ui::notice(
            p,
            &cloister_app_model::Notice::what_is_so(&warning.text),
        ));
        if warning.kind == WarningKind::DepthRatingOwed {
            if let Some(prompt) = &view.rating {
                out.push(rating::card(this, prompt, cx));
            }
        }
    }
    out
}

/// The day as one band from its start to its end: deep Slots in depth, others in the line
/// colour, and a tick for now.
fn day_line(plan: &PlanView, p: &Palette) -> Div {
    let segments = plan.slots.iter().map(|s| {
        let (from, to) = s.span;
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(relative(from))
            .w(relative((to - from).max(0.0)))
            .bg(if s.deep { depth(4) } else { p.line })
            .when(s.progress == SlotProgress::Done, |d| d.opacity(0.55))
    });
    let now = plan.now_at.map(|at| {
        div()
            .absolute()
            .top(px(-4.))
            .h(px(16.))
            .w(px(2.))
            .left(relative(at))
            .bg(p.accent)
    });
    div()
        .flex()
        .flex_col()
        .gap(space::S2)
        .child(
            div()
                .relative()
                .h(px(8.))
                .w_full()
                .bg(p.sunk)
                .rounded(radius::NONE)
                .children(segments)
                .children(now),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .child(figure_label(&plan.starts, p))
                .child(figure_label(&plan.ends, p)),
        )
}

fn figure_label(text: &str, p: &Palette) -> Div {
    Type::Figure(12.)
        .apply(div())
        .text_color(p.ink_3)
        .child(text.to_string())
}

/// Deep Hours today and this week, against Planned Deep Minutes.
fn figures(page: &TodayPage, p: &Palette) -> Div {
    let row = |figure: &str, size: f32, against: &str| {
        div()
            .flex()
            .items_baseline()
            .gap(space::S3)
            .child(Type::Figure(size).apply(div()).child(figure.to_string()))
            .child(
                Type::Body
                    .apply(div())
                    .text_color(p.ink_2)
                    .child(against.to_string()),
            )
    };
    div()
        .flex()
        .flex_col()
        .gap(space::S2)
        .child(row(&page.today.figure, 32., &page.today.against))
        .child(row(&page.week.figure, 20., &page.week.against))
}

/// The plan's heading, its Slots (or what to say when there are none) and, for today's
/// plan, the way to edit it.
fn plan(plan: &PlanView, p: &Palette, cx: &mut Context<MainView>) -> Div {
    let editable = plan.editable;
    let empty = plan.empty.clone();
    let heading = div()
        .flex()
        .items_baseline()
        .justify_between()
        .pb(space::S3)
        .child(Type::Heading.apply(div()).child(plan.heading.clone()))
        .when(editable && empty.is_none(), |d| {
            d.child(Button::new("edit-plan").link().label("Edit plan").on_click(
                cx.listener(|this, _, window, cx| this.edit_plan(Day::Today, window, cx)),
            ))
        });
    div()
        .flex()
        .flex_col()
        .child(heading)
        .when(!plan.slots.is_empty(), |d| {
            d.child(
                ui::grouped_list(p, plan.slots.iter().map(|s| slot_row(s, p)))
                    .rounded(radius::CARD)
                    .bg(p.surface),
            )
        })
        .children(empty.map(|line| {
            div()
                .pt(space::S4)
                .flex()
                .flex_col()
                .items_start()
                .gap(space::S4)
                .child(Type::Body.apply(div()).text_color(p.ink_2).child(line))
                .when(editable, |d| {
                    d.child(ui::press(
                        Button::new("plan-today")
                            .cursor_pointer()
                            .outline()
                            .h(space::TARGET)
                            .px(space::S6)
                            .label("Plan today")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.edit_plan(Day::Today, window, cx)
                            })),
                    ))
                })
        }))
}

fn slot_row(s: &SlotRow, p: &Palette) -> Div {
    let done = s.progress == SlotProgress::Done;
    let ink = if done { p.ink_3 } else { p.ink };
    ui::list_row()
        .py(space::S3)
        .child(
            Type::Figure(14.)
                .apply(div())
                .w(px(128.))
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
                .gap(space::S1)
                .child(
                    Type::Body
                        .apply(div())
                        .text_color(ink)
                        .truncate()
                        .child(s.label.clone()),
                )
                .children(s.note.clone().map(|note| {
                    Type::Label
                        .apply(div())
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.ink_3)
                        .child(note)
                })),
        )
        .when(s.deep, |d| d.child(deep_tag(p)))
}

fn deep_tag(p: &Palette) -> Div {
    Type::Label
        .apply(div())
        .flex_none()
        .h(px(22.))
        .px(space::S2)
        .rounded(radius::SMALL)
        .bg(depth(4))
        .text_color(ink_on_depth(4, p))
        .text_size(px(12.))
        .child("Deep")
}

/// After Shutdown Time: the way into the Shutdown Ritual, or that it's done.
fn ritual(link: Option<RitualLink>, p: &Palette, cx: &mut Context<MainView>) -> Option<Div> {
    Some(match link? {
        RitualLink::Due => div().flex().child(
            Button::new("begin-ritual")
                .link()
                .label(RitualLink::Due.text())
                .on_click(cx.listener(|this, _, _, cx| this.open_ritual(cx))),
        ),
        RitualLink::Completed => Type::Body
            .apply(div())
            .text_color(p.brass)
            .child(RitualLink::Completed.text()),
    })
}
