//! The Cloister settings page: your Friends (their names, with the Cloister screen for the
//! rest) and the switch that lets them open your Garden. Off by default; either way it applies
//! at once (ADR 0006). The page logic is in cloister-app-model ([`CloisterSettings`]).
//!
//! [`CloisterSettings`]: cloister_app_model::CloisterSettings

use cloister_app_model::{CloisterPage, Notice, SettingsSection};
use gpui_kit::*;

use super::{MainView, Screen};
use crate::theme::{radius, space, PaletteExt, Type};
use crate::ui;

pub fn render(this: &mut MainView, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let column = super::settings::page(&p, SettingsSection::Cloister);
    if this.cloister.read(cx).signed_in_device().is_none() {
        return column.child(ui::notice(
            &p,
            &Notice::what_is_so(
                "This Device isn't signed in. Your cloister lives with your account: sign in with cloister-device sign-in, then reopen Cloister.",
            ),
        ));
    }
    let zone = this.cloister.read(cx).today().zone();
    let names: Vec<String> = match this.cloister_screen.page(&zone, &this.cloister_settings) {
        CloisterPage::Inside { friends, .. } => friends
            .into_iter()
            .map(|f| {
                if f.tags.is_empty() {
                    f.name
                } else {
                    format!("{} ({})", f.name, f.tags.join(", "))
                }
            })
            .collect(),
        _ => vec![],
    };
    let friends_line = if names.is_empty() {
        "You aren't in a cloister. Start one or join one on the Cloister screen.".to_string()
    } else {
        names.join(", ")
    };
    let shares = this.cloister_settings.shares();
    column
        .children(
            this.cloister_settings
                .notice
                .as_ref()
                .map(|n| ui::notice(&p, n)),
        )
        .child(
            ui::card(&p, "", "Friends")
                .child(Type::Body.apply(div()).child(friends_line))
                .child(
                    Type::Body
                        .apply(div())
                        .id("open-cloister")
                        .h(space::TARGET)
                        .px(space::S6)
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .rounded(radius::CONTROL)
                        .border_1()
                        .border_color(p.ink)
                        .cursor_pointer()
                        .child("Open the Cloister screen")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.show(Screen::Cloister, window, cx)
                        })),
                ),
        )
        .child(
            ui::card(&p, "", "Your Garden")
                .child(
                    div()
                        .id("share-garden")
                        .min_h(space::TARGET)
                        .flex()
                        .items_center()
                        .gap(space::S3)
                        .cursor_pointer()
                        .child(ui::check_square(&p, shares))
                        .child(
                            Type::Body
                                .apply(div())
                                .child("Let my Friends open my Garden"),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(device) = this.cloister.read(cx).signed_in_device().cloned()
                            {
                                this.cloister_settings.set_sharing(&device, !shares);
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Type::Label
                        .apply(div())
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.ink_2)
                        .child(this.cloister_settings.switch_line()),
                ),
        )
}
