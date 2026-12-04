//! Begin a Deep Session (or, with "counts as deep work" off, a plain Block): a gpui-kit
//! dialog over Today (`docs/design/49-begin-dialog.md`). The Intent comes first and is focused
//! when it opens; the length presets and Other, the deep switch, and "More" (sites and apps
//! for this Block only, and the Quit-Social Block) follow. Escape, the close button or a click
//! outside closes it without starting anything. The Begin form (app model) decides.

use cloister_app_model::{format, BeginForm, Length, Missing, Notice, View};
use cloister_core::EntryKind;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::collapsible::Collapsible;
use gpui_kit::component::dialog::{Dialog, DialogEntrance, DialogFooter};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::Selectable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{now, MainView};
use crate::theme::{depth, radius, space, Palette, PaletteExt, Type};
use crate::ui;

/// The dialog, built from `this` each time the window's dialog layer draws.
pub fn dialog(this: &mut MainView, dialog: Dialog, cx: &mut Context<MainView>) -> Dialog {
    let p = cx.palette();
    let view = this.cloister.read(cx).view();
    let deep = this.form.deep;
    let notice = this.cloister.read(cx).notice.clone();
    let unreachable = (!view.reachable).then(Notice::unreachable);
    let closed = cx.weak_entity();
    let confirmed = cx.weak_entity();
    dialog
        .w(px(560.))
        .entrance(DialogEntrance::Fade)
        .p(px(28.))
        .title(
            Type::Display
                .apply(div())
                .text_size(px(32.))
                .line_height(px(36.))
                .child(if deep {
                    "Begin a Deep Session"
                } else {
                    "Begin a Block"
                }),
        )
        // Escape, the close button or the backdrop: nothing starts.
        .on_close(move |_, _, cx| {
            let _ = closed.update(cx, |this, cx| this.begin_dismissed(cx));
        })
        // Return never closes it: on Hold to begin it holds, as Space does.
        .on_ok(move |_, window, cx| {
            let _ = confirmed.update(cx, |this, cx| {
                if this.hold_focus.is_focused(window) {
                    this.press_hold(window, cx);
                }
            });
            false
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S6)
                .pt(space::S2)
                .children(unreachable.map(|n| ui::notice(&p, &n)))
                .children(notice.map(|n| {
                    div()
                        .id("notice")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cloister.update(cx, |c, cx| c.dismiss_notice(cx));
                        }))
                        .child(ui::notice_arriving(&p, &n))
                }))
                .when(deep, |d| d.child(intent(this, &p)))
                .child(length(this, &p, cx))
                .child(deep_switch(this, &p, cx))
                .child(more(this, &view, &p, cx)),
        )
        .footer(footer(this, &view, &p, cx))
}

fn label(p: &Palette, text: &'static str) -> Div {
    Type::Label
        .apply(div())
        .font_weight(FontWeight::NORMAL)
        .text_color(p.ink_3)
        .child(text)
}

fn intent(this: &mut MainView, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(space::S2)
        .child(
            div()
                .h(px(56.))
                .border_b_1()
                .border_color(p.ink)
                .flex()
                .items_end()
                .child(
                    Type::Intent.apply(
                        Input::new(&this.intent)
                            .appearance(false)
                            .bordered(false)
                            .h(px(52.))
                            .px_0(),
                    ),
                ),
        )
        .child(label(p, "What will you produce?"))
}

/// The presets and Other, then the minutes field (Other) and the long-Block confirmation.
fn length(this: &mut MainView, p: &Palette, cx: &mut Context<MainView>) -> Div {
    let other = this.form.is_other();
    let presets = BeginForm::PRESETS.iter().map(|&m| {
        Button::new(SharedString::from(format!("preset-{m}")))
            .cursor_pointer()
            .label(format!("{m}m"))
            .selected(this.form.length == Length::Preset(m))
    });
    let group = ButtonGroup::new("length")
        .outline()
        .children(presets)
        .child(
            Button::new("length-other")
                .cursor_pointer()
                .label("Other")
                .selected(other),
        )
        .on_click(cx.listener(|this, clicked: &Vec<usize>, window, cx| {
            match clicked.first().copied() {
                Some(i) if i < BeginForm::PRESETS.len() => {
                    this.choose_preset(BeginForm::PRESETS[i], window, cx)
                }
                Some(_) => this.choose_other(window, cx),
                None => {}
            }
        }));
    let mut column = div()
        .flex()
        .flex_col()
        .gap(space::S3)
        .child(div().flex().child(group));
    if other {
        column = column.child(
            div()
                .flex()
                .items_center()
                .gap(space::S2)
                .child(
                    div().w(px(72.)).border_b_1().border_color(p.ink).child(
                        Type::Figure(15.).apply(
                            Input::new(&this.custom)
                                .appearance(false)
                                .bordered(false)
                                .h(px(32.))
                                .px_0(),
                        ),
                    ),
                )
                .child(
                    Type::Body
                        .apply(div())
                        .text_color(p.ink_2)
                        .child("minutes, up to 24 hours"),
                ),
        );
    }
    if this.form.is_long() {
        column = column.child(
            div()
                .min_h(space::TARGET)
                .px(space::S4)
                .py(space::S3)
                .flex()
                .items_center()
                .bg(p.sunk)
                .rounded(radius::CONTROL)
                .child(
                    Checkbox::new("confirm-long")
                        .cursor_pointer()
                        .checked(this.form.long_confirmed)
                        .label("Over 4 hours. I understand this Block can't be undone.")
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.form.long_confirmed = *checked;
                            cx.notify();
                        })),
                ),
        );
    }
    column
}

fn deep_switch(this: &mut MainView, p: &Palette, cx: &mut Context<MainView>) -> Div {
    let on = this.form.deep;
    div()
        .flex()
        .flex_col()
        .gap(space::S1)
        .child(
            Switch::new("deep")
                .cursor_pointer()
                .checked(on)
                .label("Counts as deep work")
                .on_click(cx.listener(|this, on: &bool, window, cx| {
                    this.form.deep = *on;
                    if *on {
                        this.intent.update(cx, |s, cx| s.focus(window, cx));
                    }
                    cx.notify();
                })),
        )
        .child(label(
            p,
            if on {
                "A Deep Session: Intent, Depth Rating, Deep Hours."
            } else {
                "A plain Block: no Intent, no Deep Hours."
            },
        ))
}

/// "More": sites and apps for this Block only, and the Quit-Social Block. Closed, it says what
/// it holds.
fn more(this: &mut MainView, view: &View, p: &Palette, cx: &mut Context<MainView>) -> Collapsible {
    let open = this.more_open;
    let summary = this.form.extras_summary();
    let toggle = div()
        .flex()
        .items_center()
        .gap(space::S3)
        .child(
            Button::new("more")
                .link()
                .label(if open { "Less" } else { "More" })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.more_open = !this.more_open;
                    cx.notify();
                })),
        )
        .when(!open, |d| {
            d.children(summary.map(|s| Type::Label.apply(div()).text_color(p.ink_3).child(s)))
        });
    Collapsible::new()
        .open(open)
        .motion_id("begin-more")
        .gap(space::S4)
        .child(toggle)
        .content(
            div()
                .flex()
                .flex_col()
                .gap(space::S6)
                .pt(space::S2)
                .child(extras(this, p, cx))
                .child(quit_social(this, view, p, cx)),
        )
}

fn extras(this: &mut MainView, p: &Palette, cx: &mut Context<MainView>) -> Div {
    let extras = this
        .form
        .extra_domains
        .iter()
        .map(|d| (EntryKind::Domain, d.clone()))
        .chain(
            this.form
                .extra_apps
                .iter()
                .map(|a| (EntryKind::App, a.clone())),
        )
        .map(|(kind, entry)| {
            let id = SharedString::from(format!("extra-{entry}"));
            let shown = entry.clone();
            div()
                .h(px(36.))
                .pl(space::S3)
                .flex()
                .items_center()
                .gap(space::S1)
                .bg(p.surface)
                .border_1()
                .border_color(p.line)
                .rounded(radius::CONTROL)
                .child(Type::Body.apply(div()).text_size(px(15.)).child(shown))
                .child(ui::press(
                    Button::new(id)
                        .ghost()
                        .cursor_pointer()
                        .label("Remove")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.form.remove_extra(kind, &entry);
                            cx.notify();
                        })),
                ))
        })
        .collect::<Vec<_>>();
    div()
        .flex()
        .flex_col()
        .gap(space::S3)
        .child(
            Type::Heading
                .apply(div())
                .child("Sites and apps for this Block only"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(space::S2)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .border_b_1()
                        .border_color(p.ink)
                        .child(
                            Input::new(&this.extra)
                                .appearance(false)
                                .bordered(false)
                                .h(px(40.))
                                .px_0(),
                        ),
                )
                .child(ui::press(
                    Button::new("add-extra-site")
                        .cursor_pointer()
                        .outline()
                        .label("Add site")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_extra(EntryKind::Domain, window, cx)
                        })),
                ))
                .child(ui::press(
                    Button::new("add-extra-app")
                        .cursor_pointer()
                        .outline()
                        .label("Add app")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_extra(EntryKind::App, window, cx)
                        })),
                )),
        )
        .when(!extras.is_empty(), |d| {
            d.child(div().flex().flex_wrap().gap(space::S2).children(extras))
        })
        .child(label(
            p,
            "On top of the Distraction List, which is always on.",
        ))
}

/// The 30-day Quit-Social Block, with its "can't be undone" confirmation.
fn quit_social(this: &mut MainView, view: &View, p: &Palette, cx: &mut Context<MainView>) -> Div {
    let section = div()
        .flex()
        .flex_col()
        .gap(space::S3)
        .child(
            div()
                .flex()
                .items_center()
                .gap(space::S3)
                .child(Type::Heading.apply(div()).child("Quit-Social Block"))
                .child(ui::tag(p, "30 days")),
        )
        .child(label(
            p,
            "Thirty days without the Social list, on every Device. The one Block longer than 24 hours.",
        ));
    if let Some(ends) = view.quit_social_ends {
        let zone = this.cloister.read(cx).today().zone();
        return section.child(ui::status(
            p,
            format!(
                "Running. Ends {} at {}.",
                format::day(ends, &zone),
                format::clock(ends, &zone)
            ),
            true,
        ));
    }
    if !this.confirm_quit_social {
        return section.child(
            div().flex().child(ui::press(
                Button::new("quit-social")
                    .cursor_pointer()
                    .outline()
                    .label("Start a Quit-Social Block")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.confirm_quit_social = true;
                        cx.notify();
                    })),
            )),
        );
    }
    section
        .child(ui::notice(
            p,
            &Notice::what_is_so("30 days. Can't be undone."),
        ))
        .child(
            div()
                .flex()
                .gap(space::S2)
                .child(ui::press(
                    Button::new("quit-social-commit")
                        .cursor_pointer()
                        .primary()
                        .label("Begin the Quit-Social Block")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_quit_social = false;
                            this.cloister.update(cx, |c, cx| c.start_quit_social(cx));
                        })),
                ))
                .child(ui::press(
                    Button::new("quit-social-not-now")
                        .cursor_pointer()
                        .outline()
                        .label("Not now")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_quit_social = false;
                            cx.notify();
                        })),
                )),
        )
}

/// When it would end, the Deep Hours after, what is missing, and Hold to begin.
fn footer(
    this: &mut MainView,
    view: &View,
    p: &Palette,
    cx: &mut Context<MainView>,
) -> DialogFooter {
    let cloister = this.cloister.read(cx);
    let zone = cloister.today().zone();
    let summary = cloister.today().summary(&this.form, now());
    let missing = if view.reachable {
        this.form.missing()
    } else {
        None
    };
    let figures = summary.map(|s| {
        if this.form.deep {
            format!(
                "Ends {}, {} Deep Hours this week after",
                format::clock(s.ends_at, &zone),
                format::hours(s.deep_hours_after)
            )
        } else {
            format!("Ends {}", format::clock(s.ends_at, &zone))
        }
    });
    DialogFooter::new()
        .pt(space::S4)
        .border_t_1()
        .border_color(p.line)
        .justify_between()
        .items_center()
        .gap(space::S4)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(space::S1)
                .children(figures.map(|f| Type::Figure(14.).apply(div()).child(f)))
                .child(label(
                    p,
                    match missing {
                        Some(Missing::Intent) => "Write an Intent to begin.",
                        Some(Missing::Length) => "Choose a length to begin.",
                        Some(Missing::LongConfirmation) => {
                            "Confirm that this Block can't be undone."
                        }
                        None => "Can't be cancelled once begun.",
                    },
                )),
        )
        .child(div().w(px(200.)).flex_none().child(hold_button(
            this,
            p,
            view.reachable && missing.is_none(),
            cx,
        )))
}

/// A Quiet button: outlined, 48px tall.
pub(crate) fn quiet_button(
    p: &Palette,
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    Type::Body
        .apply(div())
        .id(id)
        .h(space::TARGET)
        .px(space::S4)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .border_1()
        .border_color(p.ink_3)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(15.))
        .cursor_pointer()
        .hover(|s| s.border_color(depth(3)))
        .on_click(on_click)
        .child(label)
}

/// Hold to begin: two seconds, with the pointer or a held Space or Return.
fn hold_button(
    this: &mut MainView,
    p: &Palette,
    enabled: bool,
    cx: &mut Context<MainView>,
) -> impl IntoElement {
    let progress = this.hold.progress(std::time::Instant::now());
    let holding = this.hold.is_holding();
    let label = if !enabled {
        "Hold to begin"
    } else if holding {
        "Keep holding"
    } else {
        "Hold to begin"
    };
    let base = div()
        .id("hold-to-begin")
        .track_focus(&this.hold_focus)
        .relative()
        .w_full()
        .h(px(56.))
        .overflow_hidden()
        .rounded(radius::CONTROL)
        .flex()
        .items_center()
        .justify_center();
    if !enabled {
        return base
            .border_1()
            .border_color(depth(4))
            .text_color(depth(2))
            .child(
                Type::Body
                    .apply(div())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label),
            );
    }
    base.bg(p.surface)
        .text_color(p.ink)
        .cursor_pointer()
        .on_hover(MainView::cat_watches(cx))
        .focus(|s| s.border_2().border_color(depth(3)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _: &MouseDownEvent, window, cx| {
                window.focus(&this.hold_focus, cx);
                this.press_hold(window, cx);
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| this.release_hold(cx)),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| this.release_hold(cx)),
        )
        .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
            if matches!(e.keystroke.key.as_str(), "space" | "enter") {
                this.press_hold(window, cx);
                cx.stop_propagation();
            }
        }))
        .on_key_up(cx.listener(|this, e: &KeyUpEvent, _, cx| {
            if matches!(e.keystroke.key.as_str(), "space" | "enter") {
                this.release_hold(cx);
            }
        }))
        // The fill sinks from the top over the two seconds, linearly.
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(relative(progress))
                .bg(depth(2)),
        )
        .child(
            Type::Body
                .apply(div())
                .relative()
                .font_weight(FontWeight::SEMIBOLD)
                .child(label),
        )
}
