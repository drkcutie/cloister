//! The Cat & Garth settings page: your Cat's name, kept with your account so it is the same on
//! every Device, and the one switch for Cloister's sounds, kept on this Device (so it shows
//! signed out too). The forms are cloister-app-model's [`CatNameForm`] and [`Sounds`].
//!
//! [`CatNameForm`]: cloister_app_model::CatNameForm
//! [`Sounds`]: cloister_app_model::Sounds

use cloister_app_model::{cat_view, CatScene, Notice, SettingsSection};
use gpui_kit::component::input::Input;
use gpui_kit::*;

use super::MainView;
use crate::theme::{depth, radius, space, PaletteExt, Type};
use crate::ui;

pub fn render(this: &mut MainView, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let night = this.cloister.read(cx).night();
    let column = super::settings::page(&p, SettingsSection::CatAndGarth);
    if this.cloister.read(cx).signed_in_device().is_none() {
        return column.child(sound_card(this, cx)).child(ui::notice(
            &p,
            &Notice::what_is_so(
                "This Device isn't signed in. Your Cat lives with your account: sign in with cloister-device sign-in, then reopen Cloister.",
            ),
        ));
    }
    let cat = cat_view(CatScene::Garth, &this.garth_screen.garth().cat);
    column
        .child(
            div()
                .flex()
                .items_center()
                .gap(space::S4)
                .child(crate::cat::figure(&p, night, &cat, 88., "settings"))
                .child(
                    Type::Body
                        .apply(div())
                        .text_color(p.ink_2)
                        .child(cat.description.clone()),
                ),
        )
        .child(
            ui::card(&p, "", "Your Cat's name").child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S4)
                    .child(div().w(px(320.)).child(Input::new(&this.cat_name)))
                    .child(
                        Type::Body
                            .apply(div())
                            .id("save-cat-name")
                            .h(space::TARGET)
                            .px(space::S6)
                            .flex()
                            .items_center()
                            .rounded(radius::CONTROL)
                            .bg(depth(4))
                            .text_color(p.on_deep)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.save_cat_name(cx)))
                            .child("Save"),
                    ),
            ),
        )
        .child(
            Type::Label
                .apply(div())
                .font_weight(FontWeight::NORMAL)
                .text_color(p.ink_2)
                .child("Leave it blank and your Cat goes without a name. Up to 40 characters."),
        )
        .children(this.cat_notice.clone().map(|n| ui::notice(&p, &n)))
        .child(sound_card(this, cx))
}

/// The sound switch: on by default, applies at once, this Device only.
fn sound_card(this: &MainView, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let on = this.sounds.is_on();
    ui::card(&p, "", "Sound")
        .child(
            div()
                .id("celebration-sound")
                .min_h(space::TARGET)
                .flex()
                .items_center()
                .gap(space::S3)
                .cursor_pointer()
                .child(ui::check_square(&p, on))
                .child(
                    Type::Body
                        .apply(div())
                        .child("Play Cloister's sounds when something is celebrated"),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.sounds.set_on(!on);
                    cx.notify();
                })),
        )
        .child(
            Type::Label
                .apply(div())
                .font_weight(FontWeight::NORMAL)
                .text_color(p.ink_2)
                .child(
                    "On this Device only. Sounds follow your system volume and mute, and never play during a Block.",
                ),
        )
}
