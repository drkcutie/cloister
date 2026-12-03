//! `cloister-app`: the Cloister desktop app (GPUI).
//!
//! It starts Blocks only by asking the enforcement service over IPC (`$CLOISTER_SOCKET`, or
//! `/var/run/cloister.sock`), so closing or quitting it never affects a Block, and reopening
//! it shows whatever is running. Everything it shows comes from `cloister-app-model`.

mod cat;
mod cat_rig;
mod celebration;
mod dachshund;
mod icons;
mod quick_add;
mod ritual;
mod sausage;
mod screens;
mod sound;
mod state;
mod theme;
mod tray;
mod ui;

use gpui_kit::*;

use crate::state::{Cloister, CloisterHandle};

fn main() {
    // Every time the app writes follows this Device's 12/24-hour choice (12-hour by default).
    cloister_app_model::ClockSetting::from_env().apply();
    // `--ritual`: the Shutdown Ritual window, started by the ritual launch agent while
    // cloisterd says the ritual is due. No tray, no main window.
    if std::env::args().any(|a| a == "--ritual") {
        // One kiosk at a time: a second launch (the launch agent again, another click on
        // "Begin the Shutdown Ritual") leaves the one already up alone. Held until exit.
        let path = cloister_app_model::SingleInstance::ritual_path();
        let Some(_one) = cloister_app_model::SingleInstance::acquire(&path) else {
            eprintln!("cloister-app: the Shutdown Ritual is already open");
            return;
        };
        gpui_kit::application().run(|cx| {
            gpui_kit::init(cx);
            cat::apply_reduce_motion_override(cx);
            theme::load_fonts(cx);
            theme::install(cx);
            ritual::run(cx);
        });
        return;
    }
    // The sidebar's Phosphor icons.
    let app = gpui_kit::application().with_assets(icons::Assets);
    // Clicking the Dock icon with no window open brings the main window back.
    app.on_reopen(screens::open_main_window);
    app.run(|cx| {
        gpui_kit::init(cx);
        cat::apply_reduce_motion_override(cx);
        theme::load_fonts(cx);
        theme::install(cx);
        let cloister = cx.new(Cloister::new);
        cx.set_global(CloisterHandle(cloister));
        tray::install(cx);
        screens::open_main_window(cx);
    });
}
