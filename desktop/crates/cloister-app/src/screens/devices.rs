//! The Devices & Account settings page: every Device on the account with whether it is
//! enforcing (a word beside a square), this Device's own state ("Offline, still enforcing"
//! when it can't reach the backend), and who this Device is signed in as.

use cloister_app_model::{Notice, SettingsSection};
use gpui_kit::*;

use super::MainView;
use crate::theme::{space, PaletteExt, Type};
use crate::ui;

pub fn render(this: &mut MainView, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let devices = this.cloister.read(cx).devices();
    let email = this
        .cloister
        .read(cx)
        .signed_in_device()
        .and_then(|device| device.email());
    let column = super::settings::page(&p, SettingsSection::DevicesAndAccount).child(
        ui::card(&p, "", "Sign-in").child(
            Type::Body
                .apply(div())
                .text_color(p.ink_2)
                .child(match (&devices, email) {
                    (Some(_), Some(email)) => format!("This Device is signed in as {email}."),
                    (Some(_), None) => "This Device is signed in.".to_string(),
                    (None, _) => "This Device isn't signed in. Adding to Blocklists works without it; sign in with cloister-device sign-in, then reopen Cloister, for everything else.".to_string(),
                }),
        ),
    );
    let Some(view) = devices else {
        return column.child(ui::notice(
            &p,
            &Notice::what_is_so("Devices are listed once this Device is signed in."),
        ));
    };
    let rows = view.rows.iter().map(|row| {
        div()
            .min_h(px(56.))
            .flex()
            .flex_wrap()
            .justify_between()
            .items_center()
            .gap(space::S4)
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        Type::Body
                            .apply(div())
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if row.this_device {
                                format!("{} (this Device)", row.name)
                            } else {
                                row.name.clone()
                            }),
                    )
                    .child(
                        Type::Label
                            .apply(div())
                            .font_weight(FontWeight::NORMAL)
                            .text_color(p.ink_2)
                            .child(format!("{}. {}", row.platform, row.seen)),
                    ),
            )
            .child(ui::status(&p, row.status, row.enforcing))
    });
    column.child(ui::status(&p, view.sync, view.online)).child(
        ui::card(&p, "", "Your Devices").child(div().flex().flex_col().children(rows).children(
            view.rows.is_empty().then(|| {
                Type::Body
                    .apply(div())
                    .text_color(p.ink_2)
                    .child("The list arrives once this Device reaches the backend.")
            }),
        )),
    )
}
