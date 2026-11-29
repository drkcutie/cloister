//! The Blocking settings page: the Distraction List categories (on by default) and the Work
//! List, their sites and apps, what is pending, and the Quit-Social Block. Adding takes one
//! step: paste a link or pick an installed app and it goes to the default Blocklist (Social),
//! or tap a suggestion; an entry can be moved later. Additions apply now; removals, moves off
//! a list and switching a category off take effect tomorrow, and say exactly when.

use cloister_app_model::{format, AppChoice, ListView, SettingsSection, Suggestion};
use cloister_core::{default_blocklist, EntryKind};
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::begin::quiet_button;
use super::MainView;
use crate::theme::{depth, radius, space, Palette, PaletteExt, Type};
use crate::ui;

/// At most this many installed apps are listed at once; searching narrows them.
const APPS_SHOWN: usize = 12;

pub fn render(this: &mut MainView, _window: &mut Window, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let cloister = this.cloister.read(cx);
    let view = cloister.blocklists();
    let notice = cloister.blocklists_notice.clone();
    let signed_in = cloister.signed_in();
    let zone = cloister.today().zone();
    let loosening = cloister.blocklists_loosening();
    let query = this.app_search.read(cx).value().to_string();
    let apps = if this.picking_app {
        cloister.app_choices(&query)
    } else {
        Vec::new()
    };

    let mut column = super::settings::page(&p, SettingsSection::Blocking)
        .child(Type::Body.apply(div()).text_color(p.ink_2).child(format!(
            "Additions apply now. {}",
            loosening.unwrap_or_else(|| "Removals take effect tomorrow.".into())
        )))
        .children((!view.reachable).then(|| {
            ui::notice(
                &p,
                &cloister_app_model::Notice::what_is_so(
                    "Blocklists can't be read right now. What is known keeps being enforced.",
                ),
            )
        }))
        .children(notice.map(|n| {
            div()
                .id("blocklists-notice")
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cloister.update(cx, |c, cx| c.dismiss_notice(cx));
                }))
                .child(ui::notice(&p, &n))
        }))
        .child(add_card(this, &p, signed_in, &apps, cx));

    if !view.suggestions.is_empty() {
        column = column.child(suggestions_card(&p, &view.suggestions, cx));
    }

    if !view.pending.is_empty() {
        let rows = view.pending.iter().map(|change| {
            div()
                .min_h(px(44.))
                .flex()
                .flex_wrap()
                .justify_between()
                .items_center()
                .gap(space::S4)
                .border_b_1()
                .border_color(p.line)
                .child(Type::Body.apply(div()).child(change.what.clone()))
                .child(
                    Type::Label
                        .apply(div())
                        .text_color(p.ink_2)
                        .child(change.when.clone()),
                )
        });
        column = column.child(
            ui::card(&p, "", "Pending changes").child(div().flex().flex_col().children(rows)),
        );
    }

    let lists: Vec<(String, String)> = view
        .distraction
        .iter()
        .chain(std::iter::once(&view.work))
        .map(|l| (l.id.clone(), l.title.clone()))
        .collect();
    let all = view.distraction.iter().chain(std::iter::once(&view.work));
    for (step, list) in (1..).zip(all) {
        column = column.child(list_card(this, &p, list, &lists, &format!("{step:02}"), cx));
    }

    column.child(quit_social_card(this, &p, view.quit_social_ends, &zone, cx))
}

/// Paste a link or type a site or an app, or pick an installed app: it goes to the default
/// Blocklist, with no list to choose first.
fn add_card(
    this: &mut MainView,
    p: &Palette,
    signed_in: bool,
    apps: &[AppChoice],
    cx: &mut Context<MainView>,
) -> Div {
    let default = cloister_app_model::title(&default_blocklist());
    let card = ui::card(p, "", "Add to your Blocklists")
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(space::S2)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.))
                        .border_b_1()
                        .border_color(p.ink)
                        .child(
                            Input::new(&this.entry)
                                .appearance(false)
                                .bordered(false)
                                .h(px(40.))
                                .px_0(),
                        ),
                )
                .child(quiet_button(
                    p,
                    "add-site",
                    "Add site",
                    cx.listener(|this, _, window, cx| this.add_entry(EntryKind::Domain, window, cx)),
                ))
                .child(quiet_button(
                    p,
                    "add-app",
                    "Add app",
                    cx.listener(|this, _, window, cx| this.add_entry(EntryKind::App, window, cx)),
                ))
                .child(quiet_button(
                    p,
                    "pick-app",
                    if this.picking_app {
                        "Close the app list"
                    } else {
                        "Choose an installed app"
                    },
                    cx.listener(|this, _, window, cx| this.toggle_app_picker(window, cx)),
                )),
        )
        .child(
            Type::Label
                .apply(div())
                .font_weight(FontWeight::NORMAL)
                .text_color(p.ink_3)
                .child(format!(
                    "It goes to {default}; move it to another list any time. A site covers its subdomains; an app is quit whenever it opens during a Block.{}",
                    if signed_in {
                        ""
                    } else {
                        " Adding works without signing in; removing and moving need it."
                    }
                )),
        );
    if !this.picking_app {
        return card;
    }
    let rows: Vec<_> = apps
        .iter()
        .take(APPS_SHOWN)
        .map(|app| {
            let choice = app.clone();
            let row = div()
                .id(SharedString::from(format!("app-{}-{}", app.name, app.id)))
                .min_h(px(40.))
                .flex()
                .justify_between()
                .items_center()
                .gap(space::S4)
                .border_b_1()
                .border_color(p.line)
                .child(
                    Type::Body
                        .apply(div())
                        .text_size(px(15.))
                        .child(app.name.clone()),
                );
            if app.blocked {
                row.child(ui::tag(p, "Blocked"))
            } else {
                row.cursor_pointer()
                    .hover(|s| s.bg(p.sunk))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let app = choice.clone();
                        this.cloister.update(cx, |c, cx| c.add_app(&app, cx));
                    }))
                    .child(
                        Type::Label
                            .apply(div())
                            .text_color(p.ink_2)
                            .underline()
                            .child("Add"),
                    )
            }
        })
        .collect();
    card.child(
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(
                div().w(px(320.)).border_b_1().border_color(p.ink).child(
                    Input::new(&this.app_search)
                        .appearance(false)
                        .bordered(false)
                        .h(px(40.))
                        .px_0(),
                ),
            )
            .child(div().flex().flex_col().children(rows))
            .when(apps.is_empty(), |d| {
                d.child(
                    Type::Body
                        .apply(div())
                        .text_color(p.ink_2)
                        .child("No installed app has that name."),
                )
            })
            .when(apps.len() > APPS_SHOWN, |d| {
                d.child(
                    Type::Label
                        .apply(div())
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.ink_3)
                        .child(format!(
                            "{} more. Type to narrow the list.",
                            apps.len() - APPS_SHOWN
                        )),
                )
            }),
    )
}

/// Common distractions not blocked yet: one tap adds each to its Blocklist.
fn suggestions_card(p: &Palette, suggestions: &[Suggestion], cx: &mut Context<MainView>) -> Div {
    let chips: Vec<_> = suggestions
        .iter()
        .map(|s| {
            let suggestion = s.clone();
            Type::Body
                .apply(div())
                .id(SharedString::from(format!("suggest-{}", s.entry)))
                .h(px(40.))
                .px(space::S3)
                .flex()
                .items_center()
                .gap(space::S2)
                .rounded(radius::CONTROL)
                .border_1()
                .border_color(p.line)
                .text_size(px(15.))
                .cursor_pointer()
                .hover(|d| d.border_color(depth(3)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let s = suggestion.clone();
                    this.cloister.update(cx, |c, cx| c.add_suggestion(&s, cx));
                }))
                .child(format!("+ {}", s.entry))
                .child(
                    Type::Label
                        .apply(div())
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.ink_3)
                        .child(cloister_app_model::title(&s.blocklist)),
                )
        })
        .collect();
    ui::card(p, "", "Suggestions")
        .child(
            Type::Label
                .apply(div())
                .font_weight(FontWeight::NORMAL)
                .text_color(p.ink_2)
                .child("Common distractions you haven't blocked yet. One tap adds one, from now."),
        )
        .child(div().flex().flex_wrap().gap(space::S2).children(chips))
}

fn list_card(
    this: &mut MainView,
    p: &Palette,
    list: &ListView,
    lists: &[(String, String)],
    step: &str,
    cx: &mut Context<MainView>,
) -> Div {
    let is_work = list.id == "work";
    let moving = this.moving.clone();
    let entry_row =
        |kind: EntryKind, entry: &cloister_app_model::EntryView, cx: &mut Context<MainView>| {
            let (list_id, value) = (list.id.clone(), entry.entry.clone());
            let pending = entry.badge.is_some();
            div()
                .min_h(px(40.))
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
                        .gap(space::S3)
                        .child(
                            Type::Body
                                .apply(div())
                                .text_size(px(15.))
                                .child(entry.entry.clone()),
                        )
                        .children(entry.badge.clone().map(|b| ui::tag(p, &b))),
                )
                .when(!pending, |d| {
                    let (move_list, move_value) = (list_id.clone(), value.clone());
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .child(
                                Type::Label
                                    .apply(div())
                                    .id(SharedString::from(format!(
                                        "move-{}-{}",
                                        list.id, entry.entry
                                    )))
                                    .px(space::S2)
                                    .text_color(p.ink_2)
                                    .underline()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let target = (move_list.clone(), kind, move_value.clone());
                                        this.moving = if this.moving.as_ref() == Some(&target) {
                                            None
                                        } else {
                                            Some(target)
                                        };
                                        cx.notify();
                                    }))
                                    .child("Move"),
                            )
                            .child(
                                Type::Label
                                    .apply(div())
                                    .id(SharedString::from(format!(
                                        "remove-{}-{}",
                                        list.id, entry.entry
                                    )))
                                    .px(space::S2)
                                    .text_color(p.ink_2)
                                    .underline()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let (l, v) = (list_id.clone(), value.clone());
                                        this.cloister
                                            .update(cx, |c, cx| c.remove_entry(&l, kind, &v, cx));
                                    }))
                                    .child("Remove"),
                            ),
                    )
                })
        };
    // The "Move to" choices under the entry being moved.
    let move_row = |kind: EntryKind, entry: &str, cx: &mut Context<MainView>| {
        let shown = moving
            .as_ref()
            .is_some_and(|(l, k, e)| l == &list.id && *k == kind && e == entry);
        if !shown {
            return None;
        }
        let choices: Vec<_> = lists
            .iter()
            .filter(|(id, _)| id != &list.id)
            .map(|(id, title)| {
                let (from, to, value) = (list.id.clone(), id.clone(), entry.to_string());
                Type::Label
                    .apply(div())
                    .id(SharedString::from(format!("move-to-{id}-{entry}")))
                    .h(px(36.))
                    .px(space::S3)
                    .flex()
                    .items_center()
                    .rounded(radius::CONTROL)
                    .border_1()
                    .border_color(p.line)
                    .cursor_pointer()
                    .hover(|s| s.border_color(depth(3)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.moving = None;
                        let (f, t, v) = (from.clone(), to.clone(), value.clone());
                        this.cloister
                            .update(cx, |c, cx| c.move_entry(&f, &t, kind, &v, cx));
                    }))
                    .child(title.clone())
            })
            .collect();
        Some(
            div()
                .py(space::S2)
                .flex()
                .flex_wrap()
                .items_center()
                .gap(space::S2)
                .child(
                    Type::Label
                        .apply(div())
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.ink_2)
                        .child("Move to (on the new list now, off this one tomorrow):"),
                )
                .children(choices),
        )
    };
    let mut domains = Vec::new();
    for e in &list.domains {
        domains.push(entry_row(EntryKind::Domain, e, cx));
        domains.extend(move_row(EntryKind::Domain, &e.entry, cx));
    }
    let mut apps = Vec::new();
    for e in &list.apps {
        apps.push(entry_row(EntryKind::App, e, cx));
        apps.extend(move_row(EntryKind::App, &e.entry, cx));
    }

    let header = div()
        .flex()
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap(space::S4)
        .child(if is_work {
            ui::status(
                p,
                "Blocked during Evening Lockdown, Rest Days and when added to a Block",
                false,
            )
        } else {
            ui::status(
                p,
                if list.on { "On in every Block" } else { "Off" },
                list.on,
            )
        })
        .children(list.badge.clone().map(|b| ui::tag(p, &b)))
        .when(!is_work && list.badge.is_none(), |d| {
            let (id, on) = (list.id.clone(), list.on);
            d.child(
                Type::Label
                    .apply(div())
                    .id(SharedString::from(format!("toggle-{}", list.id)))
                    .text_color(p.ink_2)
                    .underline()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = id.clone();
                        this.cloister
                            .update(cx, |c, cx| c.set_category(&id, !on, cx));
                    }))
                    .child(if on {
                        "Switch off from tomorrow"
                    } else {
                        "Switch on now"
                    }),
            )
        });

    ui::card(p, step, &list.title)
        .child(header)
        .when(!domains.is_empty(), |d| {
            d.child(ui::eyebrow(p, "Sites"))
                .child(div().flex().flex_col().children(domains))
        })
        .when(!apps.is_empty(), |d| {
            d.child(ui::eyebrow(p, "Apps"))
                .child(div().flex().flex_col().children(apps))
        })
}

fn quit_social_card(
    this: &mut MainView,
    p: &Palette,
    ends: Option<chrono::DateTime<chrono::Utc>>,
    zone: &cloister_app_model::Zone,
    cx: &mut Context<MainView>,
) -> Div {
    let card = div()
        .flex()
        .flex_col()
        .gap(space::S3)
        .px(space::S6)
        .py(px(22.))
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .rounded(radius::CARD)
        .child(
            div()
                .flex()
                .items_center()
                .gap(space::S3)
                .child(Type::Heading.apply(div()).child("Quit-Social Block"))
                .child(ui::tag(p, "30 days")),
        )
        .child(
            Type::Body
                .apply(div())
                .text_color(p.ink_2)
                .child("Thirty days without the Social list, on every Device. The one Block longer than 24 hours."),
        );
    if let Some(ends) = ends {
        return card.child(ui::status(
            p,
            format!(
                "Running. Ends {} at {}.",
                format::day(ends, zone),
                format::clock(ends, zone)
            ),
            true,
        ));
    }
    if !this.confirm_quit_social {
        return card.child(quiet_button(
            p,
            "quit-social",
            "Start a Quit-Social Block",
            cx.listener(|this, _, _, cx| {
                this.confirm_quit_social = true;
                cx.notify();
            }),
        ));
    }
    card.child(ui::notice(
        p,
        &cloister_app_model::Notice::what_is_so("30 days. Can't be undone."),
    ))
    .child(
        div()
            .flex()
            .gap(space::S2)
            .child(
                Type::Body
                    .apply(div())
                    .id("quit-social-commit")
                    .h(space::TARGET)
                    .px(space::S4)
                    .flex()
                    .items_center()
                    .rounded(radius::CONTROL)
                    .bg(depth(4))
                    .text_color(p.on_deep)
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.confirm_quit_social = false;
                        this.cloister.update(cx, |c, cx| c.start_quit_social(cx));
                    }))
                    .child("Begin the Quit-Social Block"),
            )
            .child(quiet_button(
                p,
                "quit-social-not-now",
                "Not now",
                cx.listener(|this, _, _, cx| {
                    this.confirm_quit_social = false;
                    cx.notify();
                }),
            )),
    )
}
