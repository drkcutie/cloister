//! The Schedule screen: your repeating week, seven columns on one time axis from Workday Start
//! to Shutdown Time (design: `docs/design/50-schedule.md`). Deep Slots are solid Depth 4 bars,
//! so the week's deep work reads as one pattern. The app model's [`ScheduleForm`] decides
//! everything: the days, what an edit does, whether the week would be accepted, and from when
//! each changed day applies (the ratchet). Saving goes through the backend with `PutSchedule`.

use cloister_app_model::format::{hhmm_text, hour_cycle, hour_mark};
use cloister_app_model::{Notice, PlanBackend, ScheduleDay, ScheduleForm, WeekSlot, STEP_MINUTES};
use std::time::Instant;

use cloister_sync::Device;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{depth, motion, radius, space, Palette, PaletteExt, Type};
use crate::ui;

/// Grid scale.
const PX_PER_MINUTE: f32 = 0.8;
/// The hour figures' gutter.
const GUTTER: f32 = 44.;

/// Asks the main window to open Settings ▸ Workday (where Workdays and Rest Days are set).
pub struct OpenWorkday;

pub struct ScheduleView {
    /// `None` when this Device isn't signed in: the default week, read-only.
    device: Option<Device>,
    form: ScheduleForm,
    /// The selected Slot: (ISO day, index).
    selected: Option<(u8, usize)>,
    /// The Slot just added (ISO day, index) and when, so it arrives instead of appearing.
    arrived: Option<(u8, usize, Instant)>,
    label: Entity<InputState>,
    notice: Option<Notice>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<OpenWorkday> for ScheduleView {}

impl ScheduleView {
    pub fn new(device: Option<Device>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let label = cx.new(|cx| InputState::new(window, cx).placeholder("Label this Slot"));
        let subscriptions = vec![
            cx.subscribe_in(&label, window, |this, state, event, _, cx| {
                if let (InputEvent::Change, Some((day, i))) = (event, this.selected) {
                    let text = state.read(cx).value().to_string();
                    if this.slot(day, i).is_some_and(|s| s.label != text) {
                        this.form.set_label(day, i, &text);
                        this.edited(cx);
                    }
                }
            }),
        ];
        let form = match &device {
            Some(d) => ScheduleForm::open(d),
            None => ScheduleForm::open(&SignedOut),
        };
        ScheduleView {
            device,
            form,
            selected: None,
            arrived: None,
            label,
            notice: None,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    fn slot(&self, day: u8, i: usize) -> Option<WeekSlot> {
        self.form
            .week()
            .get(usize::from(day - 1))
            .and_then(|d| d.slots.get(i).cloned())
    }

    fn select(&mut self, at: Option<(u8, usize)>, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = at;
        let text = at
            .and_then(|(d, i)| self.slot(d, i))
            .map(|s| s.label)
            .unwrap_or_default();
        self.label.update(cx, |s, cx| s.set_value(text, window, cx));
        cx.notify();
    }

    /// After any edit: say at once whether the week would be accepted.
    fn edited(&mut self, cx: &mut Context<Self>) {
        self.notice = self.device.as_ref().and_then(|d| self.form.check(d));
        cx.notify();
    }

    fn add(&mut self, day: u8, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.form.add_slot(day) {
            self.arrived = Some((day, i, Instant::now()));
            self.select(Some((day, i)), window, cx);
            self.edited(cx);
            self.label.update(cx, |s, cx| s.focus(window, cx));
        } else if let Some(full) = self.form.full_day_notice(day) {
            self.notice = Some(full);
            cx.notify();
        }
    }

    fn nudge(&mut self, resize: bool, minutes: i64, cx: &mut Context<Self>) {
        let Some((day, i)) = self.selected else {
            return;
        };
        if resize {
            self.form.resize_slot(day, i, minutes);
        } else {
            self.form.move_slot(day, i, minutes);
        }
        self.edited(cx);
    }

    fn toggle_deep(&mut self, cx: &mut Context<Self>) {
        let Some((day, i)) = self.selected else {
            return;
        };
        if let Some(s) = self.slot(day, i) {
            self.form.set_deep(day, i, !s.deep);
            self.edited(cx);
        }
    }

    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((day, i)) = self.selected else {
            return;
        };
        self.form.remove(day, i);
        self.select(None, window, cx);
        self.edited(cx);
    }

    fn copy_to_workdays(&mut self, cx: &mut Context<Self>) {
        if let Some((day, _)) = self.selected {
            self.form.copy_to_workdays(day);
            self.edited(cx);
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(device) = self.device.clone() else {
            return;
        };
        self.notice = Some(self.form.save(&device));
        if !self.form.is_changed() {
            self.select(None, window, cx);
        }
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let shift = e.keystroke.modifiers.shift;
        match e.keystroke.key.as_str() {
            "up" => self.nudge(shift, -STEP_MINUTES, cx),
            "down" => self.nudge(shift, STEP_MINUTES, cx),
            "tab" => {
                let Some((day, i)) = self.selected else {
                    return;
                };
                let week = self.form.week();
                let slots = &week[usize::from(day - 1)].slots;
                if slots.is_empty() {
                    return;
                }
                let mut order: Vec<usize> = (0..slots.len()).collect();
                order.sort_by_key(|&k| slots[k].start_minute);
                let at = order.iter().position(|&k| k == i).unwrap_or(0);
                let next = if shift {
                    (at + order.len() - 1) % order.len()
                } else {
                    (at + 1) % order.len()
                };
                self.select(Some((day, order[next])), window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// The backend when signed out: nothing saved, nothing sent.
struct SignedOut;

impl PlanBackend for SignedOut {
    fn state(&self) -> Result<cloister_core::State, String> {
        Ok(cloister_core::State::default())
    }

    fn server_time(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now()
    }

    fn send(&self, _: &cloister_core::Command) -> Result<Option<String>, String> {
        Err("not signed in".into())
    }
}

/// "3h 00m", "45m".
fn length(minutes: i64) -> String {
    cloister_app_model::format::hours(chrono::Duration::minutes(minutes))
}

impl Render for ScheduleView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.palette();
        let week = self.form.week();
        let lines = self
            .device
            .as_ref()
            .map(|d| self.form.change_lines(d))
            .unwrap_or_default();
        let signed_out = self.device.is_none().then(|| {
            Notice::what_is_so(
                "This Device isn't signed in. The Schedule is kept with the account: sign in with cloister-device.",
            )
        });
        div()
            .id("schedule")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.key(e, window, cx)))
            .px(space::S12)
            .py(px(44.))
            .max_w(px(1120.))
            .w_full()
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(28.))
            .child(header(&p, self.form.deep_minutes_a_week()))
            .children(signed_out.map(|n| ui::notice(&p, &n)))
            .child(grid(self, &p, &week, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S1)
                    .child(
                        Type::Label
                            .apply(div())
                            .font_weight(FontWeight::NORMAL)
                            .text_color(p.ink_2)
                            .child("Workdays and Rest Days are set in"),
                    )
                    .child(
                        Button::new("rest-days-link")
                            .link()
                            .small()
                            .label("Settings ▸ Workday")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenWorkday))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S8)
                    .items_start()
                    .child(slot_card(self, &p, cx))
                    .child(applies(self, &p, lines, cx)),
            )
    }
}

fn header(p: &Palette, deep_a_week: i64) -> Div {
    div()
        .flex()
        .items_end()
        .justify_between()
        .gap(space::S6)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(
                    Type::Display
                        .apply(div())
                        .text_size(px(48.))
                        .line_height(px(52.))
                        .child("Schedule"),
                )
                .child(
                    Type::Body
                        .apply(div())
                        .text_color(p.ink_2)
                        .child("The week each evening's draft Day Plan starts from."),
                ),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(space::S2)
                .child(Type::Figure(20.).apply(div()).child(length(deep_a_week)))
                .child(
                    Type::Label
                        .apply(div())
                        .text_color(p.ink_2)
                        .child("deep a week"),
                ),
        )
}

fn grid(
    this: &ScheduleView,
    p: &Palette,
    week: &[ScheduleDay],
    cx: &mut Context<ScheduleView>,
) -> Div {
    let starts = this.form.start_minute();
    let ends = this.form.end_minute();
    let height = px((ends - starts).max(1) as f32 * PX_PER_MINUTE);
    let y = move |minute: i64| px((minute - starts) as f32 * PX_PER_MINUTE);

    // Hour figures in the gutter, on the hours inside the Workday.
    let first_hour = (starts + 59) / 60 * 60;
    let hours: Vec<i64> = (first_hour..=ends).step_by(60).collect();
    let gutter = div()
        .w(px(GUTTER))
        .flex_none()
        .flex()
        .flex_col()
        .child(div().h(px(48.)))
        .child(div().relative().h(height).children(hours.iter().map(|&h| {
            Type::Figure(12.)
                .apply(div())
                .absolute()
                .top(y(h) - px(7.))
                .left_0()
                .text_color(p.ink_3)
                .child(hour_mark(h, hour_cycle()))
        })));

    let columns = week.iter().map(|day| {
        let d = day.day;
        let head = div()
            .h(px(48.))
            .flex()
            .flex_col()
            .justify_end()
            .pb(space::S1)
            .border_b_2()
            .border_color(if day.changed {
                p.accent
            } else {
                transparent_black()
            })
            .child(
                Type::Label
                    .apply(div())
                    .text_color(p.ink)
                    .child(&day.name[..3]),
            )
            .child(if day.rest_day {
                Type::Label
                    .apply(div())
                    .font_weight(FontWeight::NORMAL)
                    .text_color(p.ink_3)
                    .child("Rest Day")
            } else {
                Type::Figure(13.)
                    .apply(div())
                    .text_color(p.ink_2)
                    .child(if day.deep_minutes > 0 {
                        length(day.deep_minutes)
                    } else {
                        "–".to_string()
                    })
            });
        let body = if day.rest_day {
            div().h(height).bg(p.sunk).rounded(radius::CONTROL)
        } else {
            let lines = hours.iter().map(|&h| {
                div()
                    .absolute()
                    .top(y(h))
                    .left_0()
                    .right_0()
                    .border_t_1()
                    .border_color(p.line)
            });
            let slots = day.slots.iter().enumerate().map(|(i, s)| {
                let selected = this.selected == Some((d, i));
                let tall = (s.minutes() as f32 * PX_PER_MINUTE) >= 40.;
                let arriving = this.arrived.is_some_and(|(ad, ai, at)| {
                    (ad, ai) == (d, i) && at.elapsed() < motion::ARRIVE
                });
                let (bg, ink) = if s.deep {
                    (depth(4), p.on_deep)
                } else {
                    (p.surface, p.ink)
                };
                let row = div()
                    .id(SharedString::from(format!("week-slot-{d}-{i}")))
                    .absolute()
                    .top(y(s.start_minute))
                    .h(y(s.end_minute) - y(s.start_minute))
                    .left_0()
                    .right_0()
                    .px(space::S2)
                    .py(px(2.))
                    .overflow_hidden()
                    .rounded(radius::CONTROL)
                    .bg(bg)
                    .text_color(ink)
                    .border_1()
                    .border_color(if s.deep { depth(4) } else { p.line })
                    .when(selected, |el| el.border_2().border_color(depth(3)))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.select(Some((d, i)), window, cx);
                            window.focus(&this.focus, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        Type::Label
                            .apply(div())
                            .truncate()
                            .when(s.label.trim().is_empty(), |el| {
                                el.text_color(if s.deep { p.on_deep } else { p.ink_3 })
                            })
                            .child(if s.label.trim().is_empty() {
                                "Unlabelled".to_string()
                            } else {
                                s.label.clone()
                            }),
                    )
                    .when(tall, |el| {
                        el.child(Type::Figure(11.).apply(div()).child(format!(
                            "{}–{}",
                            hhmm_text(&s.starts()),
                            hhmm_text(&s.ends())
                        )))
                    });
                if arriving {
                    let id = SharedString::from(format!("week-slot-arrive-{d}-{i}"));
                    ui::arrive_at(id, row, y(s.start_minute))
                } else {
                    row.into_any_element()
                }
            });
            div().relative().h(height).children(lines).children(slots)
        };
        let add = (!day.rest_day && this.device.is_some()).then(|| {
            ui::press(
                Button::new(SharedString::from(format!("add-{d}")))
                    .cursor_pointer()
                    .ghost()
                    .small()
                    .label("Add a Slot")
                    .on_click(cx.listener(move |this, _, window, cx| this.add(d, window, cx))),
            )
        });
        div()
            .flex_1()
            .min_w(px(88.))
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(head)
            .child(body)
            .children(add)
    });

    div().flex().gap(space::S2).child(gutter).children(columns)
}

fn slot_card(this: &ScheduleView, p: &Palette, cx: &mut Context<ScheduleView>) -> Div {
    let frame = div()
        .flex_grow(1.)
        .flex_basis(px(360.))
        .min_w(px(320.))
        .max_w(px(520.));
    let selected = this
        .selected
        .and_then(|(d, i)| this.slot(d, i).map(|s| (d, s)));
    let Some((day, slot)) = selected else {
        return frame.child(
            ui::card(p, "", "Slots").child(
                Type::Body
                    .apply(div())
                    .text_color(p.ink_2)
                    .child("Select a Slot, or add one under its day. With a Slot selected: Up and Down move it, Shift+Up and Shift+Down change its end, Tab picks the next one."),
            ),
        );
    };
    let name = this.form.week()[usize::from(day - 1)].name;
    let entity = cx.entity();
    let step = |id: &'static str, text: &'static str, resize: bool, minutes: i64| {
        let entity = entity.clone();
        ui::press(
            Button::new(id)
                .cursor_pointer()
                .outline()
                .label(text)
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| this.nudge(resize, minutes, cx));
                }),
        )
    };
    let deep_toggle = div()
        .h(space::TARGET)
        .flex()
        .items_center()
        .gap(space::S3)
        .child(
            Checkbox::new("week-slot-deep")
                .cursor_pointer()
                .checked(slot.deep)
                .label("Deep")
                .on_click(cx.listener(|this, _, _, cx| this.toggle_deep(cx))),
        )
        .child(
            Type::Label
                .apply(div())
                .font_weight(FontWeight::NORMAL)
                .text_color(p.ink_3)
                .child(if slot.deep {
                    "Becomes a Deep Session at its start. The label is its Intent."
                } else {
                    "A label only. Nothing is blocked."
                }),
        );
    let link = |id: &'static str, text: String| Button::new(id).link().label(text);
    frame.child(
        ui::card(
            p,
            "",
            &format!(
                "{name} {} – {}",
                hhmm_text(&slot.starts()),
                hhmm_text(&slot.ends())
            ),
        )
        .child(
            div()
                .h(px(44.))
                .border_b_1()
                .border_color(p.ink)
                .flex()
                .items_end()
                .child(
                    Input::new(&this.label)
                        .appearance(false)
                        .bordered(false)
                        .px_0(),
                ),
        )
        .child(deep_toggle)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(step("week-earlier", "Earlier", false, -STEP_MINUTES))
                .child(step("week-later", "Later", false, STEP_MINUTES))
                .child(step("week-shorter", "Shorter", true, -STEP_MINUTES))
                .child(step("week-longer", "Longer", true, STEP_MINUTES)),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S6)
                .child(
                    link("copy-day", format!("Copy {name} to every Workday"))
                        .on_click(cx.listener(|this, _, _, cx| this.copy_to_workdays(cx))),
                )
                .child(
                    link("week-remove", "Take off the Schedule".into())
                        .on_click(cx.listener(|this, _, window, cx| this.remove(window, cx))),
                ),
        ),
    )
}

fn applies(
    this: &ScheduleView,
    p: &Palette,
    lines: Vec<String>,
    cx: &mut Context<ScheduleView>,
) -> Div {
    let enabled = this.device.is_some() && this.form.is_changed();
    div()
        .flex_grow(1.)
        .flex_basis(px(320.))
        .min_w(px(280.))
        .max_w(px(480.))
        .flex()
        .flex_col()
        .gap(space::S4)
        .child(ui::eyebrow(p, "When this applies"))
        .when(lines.is_empty(), |d| {
            d.child(
                Type::Body
                    .apply(div())
                    .text_color(p.ink_2)
                    .child("Nothing changed."),
            )
        })
        .when(!lines.is_empty(), |d| {
            d.child(ui::grouped_list(
                p,
                lines
                    .into_iter()
                    .map(|line| ui::list_row().child(Type::Body.apply(div()).child(line))),
            ))
        })
        .child(
            Type::Label
                .apply(div())
                .font_weight(FontWeight::NORMAL)
                .text_color(p.ink_2)
                .child("More deep time applies now. A day that has started, or would lose deep time, keeps the plan it has."),
        )
        .children(this.notice.clone().map(|n| ui::notice_arriving(p, &n)))
        .child(
            div().flex().child(
                ui::press(Button::new("save-schedule")
                    .primary()
                    .large()
                    .label("Save Schedule")
                    .disabled(!enabled)
                    .when(enabled, |b| b.cursor_pointer())
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))))
                    .enabled(enabled),
            ),
        )
}
