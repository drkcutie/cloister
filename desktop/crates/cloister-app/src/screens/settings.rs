//! The Settings screen's frame ([`tabbed`]: the heading and the tabs) and its Workday tab:
//! Workdays, Workday Start, Shutdown Time, the time zone (chosen once, with the first
//! settings), the weekly Deep Hours target, and the Daily Target and 12- or 24-hour time on
//! this Device. Stricter
//! changes apply now; looser ones wait.
//! Next to each field it says exactly when a looser value would take effect, and waiting
//! changes are listed with when.

use cloister_app_model::format::{hhmm_text, HourCycle};
use cloister_app_model::{
    loosening_note, pending_changes, Notice, SettingsField, SettingsForm, DAILY_TARGET_HOURS,
};
use gpui_kit::component::button::{Button, ButtonGroup};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::MainView;
use crate::theme::{depth, radius, space, Palette, PaletteExt, Type};
use crate::ui;

const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

pub fn render(this: &mut MainView, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let column = page();
    let Some(device) = this.cloister.read(cx).signed_in_device().cloned() else {
        return column
            .child(ui::notice(
                &p,
                &Notice::what_is_so(
                    "This Device isn't signed in. Sign in with cloister-device sign-in, then reopen Cloister.",
                ),
            ))
            .child(clock_field(this, cx))
            .child(daily_target_field(this, cx));
    };
    let form = this
        .settings
        .get_or_insert_with(|| SettingsForm::open(&device));
    let workdays = div().flex().gap(space::S2).children((1..=7u8).map(|d| {
        let on = form.is_workday(d);
        Type::Label
            .apply(div())
            .id(SharedString::from(format!("workday-{d}")))
            .w(px(56.))
            .h(space::TARGET)
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(if on { depth(4) } else { p.line })
            .when(on, |el| el.bg(depth(4)).text_color(p.on_deep))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(f) = this.settings.as_mut() {
                    f.toggle_workday(d);
                }
                cx.notify();
            }))
            .child(DAYS[usize::from(d - 1)])
    }));
    let start = hhmm_text(form.workday_start());
    let shutdown = hhmm_text(form.shutdown_time());
    let target = form.weekly_target();
    let tz_editable = form.time_zone_editable();
    let tz = form.time_zone().to_string();
    let zone = this.cloister.read(cx).today().zone();
    let state = device.state().unwrap_or_default();
    let now = device.server_time();
    let pending = pending_changes(&state, now, &zone);
    let note = |f: SettingsField| loosening_note(f, &state, now, &zone);
    column
        .child(field(
            &p,
            "Workdays",
            workdays,
            note(SettingsField::Workdays),
        ))
        .child(field(
            &p,
            "Workday Start",
            stepper(&p, "start", &start, cx, |f, by| {
                let t = SettingsForm::nudge(f.workday_start(), by);
                f.set_workday_start(&t);
            }),
            note(SettingsField::WorkdayStart),
        ))
        .child(field(
            &p,
            "Shutdown Time",
            stepper(&p, "shutdown", &shutdown, cx, |f, by| {
                let t = SettingsForm::nudge(f.shutdown_time(), by);
                f.set_shutdown_time(&t);
            }),
            note(SettingsField::ShutdownTime),
        ))
        .child(field(
            &p,
            "Time zone",
            if tz_editable {
                div()
                    .w(px(320.))
                    .child(Input::new(&this.settings_time_zone))
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(Type::Body.apply(div()).child(tz))
                    .child(
                        Type::Label
                            .apply(div())
                            .font_weight(FontWeight::NORMAL)
                            .text_color(p.ink_2)
                            .child("Set with the first settings."),
                    )
            },
            None,
        ))
        .child(field(
            &p,
            "Weekly Deep Hours target",
            stepper(&p, "target", &format!("{target} h"), cx, |f, by| {
                let next = i64::from(f.weekly_target()) + by.signum();
                f.set_weekly_target(next.clamp(1, 100) as u16);
            }),
            note(SettingsField::DeepHoursTarget),
        ))
        .child(daily_target_field(this, cx))
        .child(clock_field(this, cx))
        .child(
            Type::Label
                .apply(div())
                .font_weight(FontWeight::NORMAL)
                .text_color(p.ink_2)
                .child("Stricter changes apply now. Looser ones wait, as each field says."),
        )
        .children(
            this.settings_notice
                .clone()
                .map(|n| ui::notice_arriving(&p, &n)),
        )
        .child(
            Type::Body
                .apply(div())
                .id("save-settings")
                .h(space::TARGET)
                .px(space::S6)
                .flex()
                .items_center()
                .w(px(160.))
                .justify_center()
                .rounded(radius::CONTROL)
                .bg(depth(4))
                .text_color(p.on_deep)
                .cursor_pointer()
                .on_hover(MainView::cat_watches(cx))
                .on_click(cx.listener(|this, _, _, cx| this.save_settings(cx)))
                .child("Save"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(ui::eyebrow(&p, "Waiting to take effect"))
                .when(pending.is_empty(), |d| {
                    d.child(
                        Type::Body
                            .apply(div())
                            .text_color(p.ink_2)
                            .child("Nothing is waiting."),
                    )
                })
                .when(!pending.is_empty(), |d| {
                    d.child(ui::grouped_list(
                        &p,
                        pending
                            .into_iter()
                            .map(|line| ui::list_row().child(Type::Body.apply(div()).child(line))),
                    ))
                }),
        )
}

/// A Settings tab's content column; [`tabbed`] puts the heading and the tabs above it.
pub(super) fn page() -> Div {
    div().flex().flex_col().gap(px(28.))
}

/// The Settings screen: one heading, the tabs (from the model's [`Navigation::tabs`]), the
/// selected tab's one line saying what it controls, then `content`.
///
/// [`Navigation::tabs`]: cloister_app_model::Navigation::tabs
pub(super) fn tabbed(this: &mut MainView, content: Div, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let tabs = this.nav.tabs();
    let line = tabs.iter().find(|t| t.selected).map_or("", |t| t.line);
    let sections: Vec<_> = tabs.iter().map(|t| t.section).collect();
    // gpui-kit's underline TabBar: ink_2 tabs on the theme's 1 px line, the selected one in ink
    // with the primary rule under it (theme.rs). Large is its 16 px, 44 px tall size.
    let row = TabBar::new("settings-tabs")
        .underline()
        .large()
        .w_full()
        .when_some(tabs.iter().position(|t| t.selected), |bar, ix| {
            bar.selected_index(ix)
        })
        .children(tabs.iter().map(|tab| {
            Tab::new()
                .label(tab.title)
                .when(tab.selected, |t| t.font_weight(FontWeight::SEMIBOLD))
        }))
        .on_click(cx.listener(move |this, ix: &usize, window, cx| {
            if let Some(&section) = sections.get(*ix) {
                this.show_tab(section, window, cx);
            }
        }));
    div()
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
                .gap(space::S4)
                .child(
                    Type::Display
                        .apply(div())
                        .text_size(px(48.))
                        .line_height(px(52.))
                        .child("Settings"),
                )
                .child(row)
                .child(Type::Body.apply(div()).text_color(p.ink_2).child(line)),
        )
        .child(content)
}

/// 12-hour ("1:00 PM", the default) or 24-hour time, on this Device only. Applies at once,
/// signed in or not: it's how this Device writes the time, not a rule.
fn clock_field(this: &mut MainView, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let on = this.clock.cycle() == HourCycle::TwentyFour;
    field(
        &p,
        "Clock",
        div().child(
            Switch::new("clock-24-hour")
                .cursor_pointer()
                .checked(on)
                .label("Use 24-hour time")
                .on_click(cx.listener(|this, on: &bool, _, cx| {
                    this.clock.set(if *on {
                        HourCycle::TwentyFour
                    } else {
                        HourCycle::Twelve
                    });
                    this.clock.apply();
                    cx.notify();
                })),
        ),
        Some("On this Device only. Applies at once.".into()),
    )
}

/// The Daily Target (ADR 0012): the Deep Hours a day Today's graph measures against, 4 to 8,
/// on this Device only. Applies at once, signed in or not: it decides what the graph draws,
/// never a rule.
fn daily_target_field(this: &mut MainView, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let hours = this.cloister.read(cx).today().daily_target();
    let choices: Vec<u8> = DAILY_TARGET_HOURS.collect();
    let picked = choices.clone();
    field(
        &p,
        "Daily Deep Hours target",
        div().child(
            ButtonGroup::new("daily-target")
                .outline()
                .children(choices.iter().map(|h| {
                    Button::new(SharedString::from(format!("daily-target-{h}")))
                        .cursor_pointer()
                        .label(format!("{h} h"))
                        .selected(*h == hours)
                }))
                .on_click(cx.listener(move |this, clicked: &Vec<usize>, _, cx| {
                    if let Some(h) = clicked.first().and_then(|i| picked.get(*i)) {
                        let h = *h;
                        this.cloister.update(cx, |c, cx| c.set_daily_target(h, cx));
                    }
                })),
        ),
        Some(
            "What Today's graph measures your day against. On this Device only. Applies at once."
                .into(),
        ),
    )
}

/// A labelled field, with when a looser value takes effect beside it.
fn field(p: &Palette, label: &str, control: Div, note: Option<String>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(space::S6)
        .child(
            Type::Heading
                .apply(div())
                .w(px(240.))
                .flex_none()
                .text_color(p.ink)
                .child(label.to_string()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(control)
                .children(note.map(|n| {
                    Type::Label
                        .apply(div())
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.ink_2)
                        .child(n)
                })),
        )
}

/// "Earlier  09:00  Later": 15-minute steps (for the target: one hour).
fn stepper(
    p: &Palette,
    id: &'static str,
    value: &str,
    cx: &mut Context<MainView>,
    change: fn(&mut SettingsForm, i64),
) -> Div {
    let button = |label: &'static str, by: i64, cx: &mut Context<MainView>| {
        Type::Label
            .apply(div())
            .id(SharedString::from(format!("{id}-{label}")))
            .h(space::TARGET)
            .px(space::S4)
            .flex()
            .items_center()
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(p.ink)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(f) = this.settings.as_mut() {
                    change(f, by);
                }
                cx.notify();
            }))
            .child(label)
    };
    div()
        .flex()
        .items_center()
        .gap(space::S3)
        .child(button("Less", -15, cx))
        .child(
            Type::Figure(20.)
                .apply(div())
                .w(px(96.))
                .flex()
                .justify_center()
                .child(value.to_string()),
        )
        .child(button("More", 15, cx))
}
