//! Cloister: your cloister and its Friends. Outside one, start a cloister (becoming its Host)
//! or join with a pasted code, seeing who's in and what Friends see before accepting. Inside,
//! every Friend as their Cat (placeholder art keyed by pose) with their latest verdict, its
//! line, their Streak, the weekly view, each Friend's Receipt history with the Bell on their
//! Fell Off Receipts, the invite to copy, leaving (at your next Workday Start) and, for the
//! Host, removal. A Friend who shares their Garden has a name that opens it. It updates live:
//! the app re-reads the view when Realtime says the cloister changed, and every minute. The
//! backend decides everything; the view logic is in cloister-app-model.

use cloister_app_model::{
    BellState, CatRow, CloisterPage, FriendRow, InviteHold, Notice, ReceiptRow, ReceiptVerdict,
};
use cloister_sync::Pose;
use gpui_kit::component::input::Input;
use gpui_kit::*;

use super::MainView;
use crate::theme::{depth, radius, space, Palette, PaletteExt, Type};
use crate::ui;

/// A button: filled for the main action, outlined otherwise.
fn button(p: &Palette, id: impl Into<SharedString>, label: &str, primary: bool) -> Stateful<Div> {
    let el = Type::Body
        .apply(div())
        .id(ElementId::Name(id.into()))
        .h(space::TARGET)
        .px(space::S6)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .cursor_pointer()
        .child(label.to_string());
    if primary {
        el.bg(depth(4)).text_color(p.on_deep)
    } else {
        el.border_1().border_color(p.ink).text_color(p.ink)
    }
}

fn label(p: &Palette, text: impl Into<SharedString>) -> Div {
    Type::Label
        .apply(div())
        .font_weight(FontWeight::NORMAL)
        .text_color(p.ink_2)
        .child(text.into())
}

pub fn render(this: &mut MainView, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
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
                        .child("Your cloister"),
                )
                .child(label(
                    &p,
                    "Up to 8 Friends who see each other's days. Nobody watches without being watched.",
                )),
        );
    let notice = this.cloister_screen.notice.clone();
    let column = column.children(notice.map(|n| ui::notice(&p, &n)));
    if this.cloister.read(cx).signed_in_device().is_none() {
        return render_signed_out(this, column, &p, cx);
    }
    // Live: take the shared view whenever the app has read a newer one.
    let newer = this
        .cloister
        .read(cx)
        .cloister_since(this.cloister_seen)
        .map(|(seq, view)| (seq, view.clone()));
    if let Some((seq, view)) = newer {
        this.cloister_seen = seq;
        this.cloister_screen.set_view(view);
    }
    let zone = this.cloister.read(cx).today().zone();
    match this.cloister_screen.page(&zone, &this.cloister_settings) {
        CloisterPage::Outside { removed } => {
            column
                .children(removed.map(|text| {
                    div()
                        .flex()
                        .items_center()
                        .gap(space::S4)
                        .child(ui::notice(&p, &Notice::what_is_so(text)))
                        .child(button(&p, "dismiss-removal", "Dismiss", false).on_click(
                            cx.listener(|this, _, _, cx| {
                                if let Some(device) =
                                    this.cloister.read(cx).signed_in_device().cloned()
                                {
                                    this.cloister_screen.dismiss_removal(&device);
                                }
                                cx.notify();
                            }),
                        ))
                }))
                .child(
                    ui::card(&p, "1", "Start a cloister").child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::S3)
                            .child(label(
                                &p,
                                "You become its Host. Choose the name your Friends will see.",
                            ))
                            .child(div().w(px(320.)).child(Input::new(&this.cloister_name)))
                            .child(
                                button(&p, "start-cloister", "Start a cloister", true).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        let name = this.cloister_name.read(cx).value().to_string();
                                        if let Some(device) =
                                            this.cloister.read(cx).signed_in_device().cloned()
                                        {
                                            this.cloister_screen.start(&device, &name);
                                        }
                                        cx.notify();
                                    }),
                                ),
                            ),
                    ),
                )
                .child(join_card(this, &p, cx))
        }
        CloisterPage::Preview {
            friends,
            expires,
            friends_see,
            never_shared,
        } => {
            column.child(
                ui::card(&p, "", "Join this cloister")
                    .child(ui::eyebrow(&p, "Who's in"))
                    .children(
                        friends
                            .into_iter()
                            .map(|f| Type::Body.apply(div()).child(f)),
                    )
                    .child(label(&p, expires))
                    .child(ui::eyebrow(&p, "Here's exactly what Friends see about you"))
                    .children(
                        friends_see
                            .iter()
                            .map(|line| Type::Body.apply(div()).child(*line)),
                    )
                    .child(
                        Type::Body
                            .apply(div())
                            .text_color(p.ink_2)
                            .child(never_shared),
                    )
                    .child(label(&p, "Choose the name your Friends will see."))
                    .child(div().w(px(320.)).child(Input::new(&this.cloister_name)))
                    .child(
                        div()
                            .flex()
                            .gap(space::S3)
                            .child(
                                button(&p, "accept-invite", "Join", true).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        let name = this.cloister_name.read(cx).value().to_string();
                                        if let Some(device) =
                                            this.cloister.read(cx).signed_in_device().cloned()
                                        {
                                            this.cloister_screen.join(&device, &name);
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(button(&p, "cancel-join", "Not now", false).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.cloister_screen.cancel_join();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
        }
        CloisterPage::Inside {
            friends,
            invite,
            you_are_host,
            count,
        } => {
            let history_card = receipts_card(&p, &friends, cx);
            let week_card = week_card(&p, &friends);
            let rows = friends
                .into_iter()
                .map(|f| {
                    let account = f.account.clone();
                    div()
                        .min_h(px(56.))
                        .py(space::S2)
                        .flex()
                        .justify_between()
                        .items_center()
                        .gap(space::S4)
                        .border_b_1()
                        .border_color(p.line)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(space::S4)
                                .child(cat_art(&p, &f.cat))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(space::S1)
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(space::S2)
                                                .child(friend_name(&p, &f, cx))
                                                .children(f.tags.iter().map(|t| ui::tag(&p, t))),
                                        )
                                        .child(label(&p, f.streak.clone()))
                                        .child(label(&p, f.cat.caption.clone()))
                                        .children(f.latest.as_ref().map(|r| latest_receipt(&p, r)))
                                        .children(f.leaving.map(|l| label(&p, l))),
                                ),
                        )
                        .children(f.removable.then(|| {
                            button(&p, format!("remove-{account}"), "Remove", false).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(device) =
                                        this.cloister.read(cx).signed_in_device().cloned()
                                    {
                                        this.cloister_screen.remove(&device, &account);
                                    }
                                    cx.notify();
                                }),
                            )
                        }))
                })
                .collect::<Vec<_>>();
            let invite_card = ui::card(&p, "", "Bring a Friend in").child(match invite {
                Some(invite) => {
                    let share = invite.share_text.clone();
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::S3)
                        .child(label(&p, "Send this invite code. Anyone with it can join."))
                        .child(Type::Figure(18.).apply(div()).child(invite.code.clone()))
                        .child(label(&p, invite.expires.clone()))
                        .child(
                            div()
                                .flex()
                                .gap(space::S3)
                                .child(button(&p, "copy-invite", "Copy invite", true).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            share.clone(),
                                        ));
                                        this.cloister_screen.notice =
                                            Some(Notice::recorded("Invite copied."));
                                        cx.notify();
                                    }),
                                ))
                                .child(new_invite_button(&p, "New invite", cx)),
                        )
                }
                None => div()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(label(
                        &p,
                        "Any Friend can create an invite. It's open for 7 days.",
                    ))
                    .child(new_invite_button(&p, "Create an invite", cx)),
            });
            column
                .child(
                    ui::card(&p, "", "Friends")
                        .child(label(&p, count))
                        .child(div().flex().flex_col().children(rows)),
                )
                .child(week_card)
                .child(history_card)
                .child(invite_card)
                .child(
                    ui::card(&p, "", "Leave")
                        .child(label(
                            &p,
                            if you_are_host {
                                "Leaving takes effect at your next Workday Start. Then the longest-standing Friend becomes Host."
                            } else {
                                "Leaving takes effect at your next Workday Start. Until then you're a full Friend."
                            },
                        ))
                        .child(button(&p, "leave-cloister", "Leave this cloister", false).on_click(
                            cx.listener(|this, _, _, cx| {
                                let zone = this.cloister.read(cx).today().zone();
                                if let Some(device) = this.cloister.read(cx).signed_in_device().cloned() {
                                    this.cloister_screen.leave(&device, &zone);
                                }
                                cx.notify();
                            }),
                        )),
                )
        }
    }
}

/// Placeholder art for a Friend's Cat, keyed by pose (`cat.art`): a head with two ears, raised
/// when belled, and a mark for the pose. The designed Cat replaces this without other changes.
fn cat_art(p: &Palette, cat: &CatRow) -> Div {
    let (mark, ears_up, faded) = match cat.pose {
        Pose::Deep => ("\u{2026}", false, false),
        Pose::Belled => ("!", true, false),
        Pose::Asleep => ("z", false, false),
        Pose::Calm => ("~", false, false),
        Pose::Away => ("", false, true),
        Pose::Idle => ("\u{b7}", false, false),
    };
    let ear = || {
        div()
            .size(px(10.))
            .flex_none()
            .bg(if faded { p.line } else { p.brass_tint })
            .border_1()
            .border_color(if faded { p.line } else { p.brass })
    };
    div()
        .w(px(44.))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .child(
            div()
                .w(px(36.))
                .flex()
                .justify_between()
                .mb(if ears_up { px(2.) } else { px(-3.) })
                .child(ear())
                .child(ear()),
        )
        .child(
            Type::Body
                .apply(div())
                .size(px(36.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(12.))
                .border_1()
                .border_color(if faded { p.line } else { p.brass })
                .bg(if faded { p.line } else { p.brass_tint })
                .text_color(p.ink)
                .child(mark),
        )
}

/// A Friend's name. While it opens their Garden (the model decides: they share it with you)
/// it opens it, alone on the screen and only to look at (ADR 0006); otherwise it is just
/// their name.
fn friend_name(p: &Palette, f: &FriendRow, cx: &mut Context<MainView>) -> Stateful<Div> {
    let name = Type::Body
        .apply(div())
        .id(ElementId::Name(format!("name-{}", f.account).into()))
        .font_weight(FontWeight::SEMIBOLD)
        .child(f.name.clone());
    if !f.opens_garden {
        return name;
    }
    let account = f.account.clone();
    name.underline()
        .text_decoration_color(p.brass)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(device) = this.cloister.read(cx).signed_in_device().cloned() {
                this.friend_garden =
                    this.cloister_screen
                        .open_garden(&device, &this.cloister_settings, &account);
            }
            cx.notify();
        }))
}

/// A verdict beside its square, then its line: "Locked In · Fri 9 Jan", "The plan held."
fn latest_receipt(p: &Palette, r: &ReceiptRow) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(ui::status(
            p,
            format!("{} · {}", r.verdict.label(), r.date),
            r.verdict == ReceiptVerdict::LockedIn,
        ))
        .children(r.line.map(|line| label(p, line)))
}

/// The Bell on a Friend's Fell Off Receipt: a button until you ring it, then a note.
fn bell(p: &Palette, account: &str, r: &ReceiptRow, cx: &mut Context<MainView>) -> Option<Div> {
    match r.bell {
        BellState::None => None,
        BellState::Rung => Some(label(p, "You rang the Bell")),
        BellState::Ring => {
            let (account, day) = (account.to_string(), r.day);
            Some(div().child(
                button(p, format!("ring-{account}-{day}"), "Ring the Bell", false).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(device) = this.cloister.read(cx).signed_in_device().cloned() {
                            this.cloister_screen.ring(&device, &account, day);
                        }
                        cx.notify();
                    }),
                ),
            ))
        }
    }
}

fn receipt_line(p: &Palette, account: &str, r: &ReceiptRow, cx: &mut Context<MainView>) -> Div {
    div()
        .py(space::S1)
        .flex()
        .items_center()
        .gap(space::S4)
        .child(div().w(px(96.)).flex_none().child(label(p, r.date.clone())))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(ui::status(
                    p,
                    r.verdict.label(),
                    r.verdict == ReceiptVerdict::LockedIn,
                ))
                .children(r.line.map(|line| label(p, line)))
                .children((!r.details.is_empty()).then(|| label(p, r.details.join(" · ")))),
        )
        .children(bell(p, account, r, cx))
}

/// Each Friend's recent Receipts, newest first.
fn receipts_card(p: &Palette, friends: &[FriendRow], cx: &mut Context<MainView>) -> Div {
    ui::card(p, "", "Receipts").child(div().flex().flex_col().gap(space::S4).children(
        friends.iter().map(|f| {
            div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(ui::eyebrow(p, &f.name))
                .children(
                    f.history.is_empty().then(|| {
                        label(p, "No Receipt yet. One posts when a day of theirs closes.")
                    }),
                )
                .children(
                    f.history
                        .iter()
                        .map(|r| receipt_line(p, &f.account, r, cx))
                        .collect::<Vec<_>>(),
                )
        }),
    ))
}

/// Each Friend's week, in the cloister's order: counts only, no ranking.
fn week_card(p: &Palette, friends: &[FriendRow]) -> Div {
    ui::card(p, "", "This week").child(div().flex().flex_col().children(friends.iter().map(|f| {
        div()
            .py(space::S2)
            .flex()
            .gap(space::S4)
            .border_b_1()
            .border_color(p.line)
            .child(
                div().w(px(140.)).flex_none().child(
                    Type::Body
                        .apply(div())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(f.name.clone()),
                ),
            )
            .children(f.week.as_ref().map(|w| {
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S4)
                    .child(Type::Body.apply(div()).child(w.locked_in.clone()))
                    .child(label(p, w.missed_rituals.clone()))
                    .child(label(p, w.shutdown_delays.clone()))
                    .child(label(p, w.breaches.clone()))
            }))
    })))
}

fn new_invite_button(p: &Palette, text: &str, cx: &mut Context<MainView>) -> Stateful<Div> {
    button(p, "create-invite", text, false).on_click(cx.listener(|this, _, _, cx| {
        if let Some(device) = this.cloister.read(cx).signed_in_device().cloned() {
            this.cloister_screen.create_invite(&device);
        }
        cx.notify();
    }))
}

fn join_card(this: &mut MainView, p: &Palette, cx: &mut Context<MainView>) -> Div {
    ui::card(p, "2", "Join a cloister").child(
        div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(label(
                p,
                "Paste the invite code or link a Friend sent you. You'll see who's in before you accept.",
            ))
            .child(div().w(px(420.)).child(Input::new(&this.cloister_code)))
            .child(button(p, "look-up-invite", "Look it up", true).on_click(cx.listener(
                |this, _, _, cx| {
                    let code = this.cloister_code.read(cx).value().to_string();
                    match this.cloister.read(cx).signed_in_device().cloned() {
                        Some(device) => this.cloister_screen.look_up(&device, &code),
                        None => {
                            this.cloister_screen.notice = Some(
                                match InviteHold::from_env().hold(&code) {
                                    Ok(()) => Notice::recorded(
                                        "Invite kept. Sign in, and it's here waiting when you reopen Cloister.",
                                    ),
                                    Err(n) => n,
                                },
                            );
                        }
                    }
                    cx.notify();
                },
            ))),
    )
}

fn render_signed_out(
    this: &mut MainView,
    column: Div,
    p: &Palette,
    cx: &mut Context<MainView>,
) -> Div {
    column
        .child(ui::notice(
            p,
            &Notice::what_is_so(
                "This Device isn't signed in. Sign in with cloister-device sign-in, then reopen Cloister.",
            ),
        ))
        .child(join_card(this, p, cx))
}
