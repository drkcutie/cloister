//! Add from the tray: a small window, opened from the menu-bar item, with one field that takes
//! a pasted link. Enter (or Add) puts the site on the default Blocklist through the same model
//! call as the Blocking page, from now. It works signed out too: additions only tighten.

use cloister_app_model::{Notice, NoticeKind};
use cloister_core::EntryKind;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;

use crate::screens::quiet_button;
use crate::state::CloisterHandle;
use crate::theme::{space, PaletteExt, Type, SANS};
use crate::ui;

pub struct QuickAdd {
    site: Entity<InputState>,
    notice: Option<Notice>,
    _subscriptions: Vec<Subscription>,
}

/// Open the quick-add window, or bring it forward.
pub fn open(cx: &mut App) {
    for window in cx.windows() {
        if let Some(view) = window.downcast::<QuickAdd>() {
            let _ = view.update(cx, |_, window, _| window.activate_window());
            cx.activate(true);
            return;
        }
    }
    let bounds = Bounds::centered(None, size(px(520.), px(240.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Add a site to Blocklists".into()),
            ..Default::default()
        }),
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    if let Err(e) = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| QuickAdd::new(window, cx))
    }) {
        eprintln!("cloister-app: opening quick add failed: {e}");
    }
    cx.activate(true);
}

impl QuickAdd {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let site = cx.new(|cx| InputState::new(window, cx).placeholder("Paste a link or a site"));
        let subscriptions = vec![
            cx.subscribe_in(&site, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.add(window, cx);
                }
            }),
        ];
        site.update(cx, |s, cx| s.focus(window, cx));
        QuickAdd {
            site,
            notice: None,
            _subscriptions: subscriptions,
        }
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.site.read(cx).value().to_string();
        if input.trim().is_empty() {
            return;
        }
        let Some(cloister) = cx.try_global::<CloisterHandle>().map(|h| h.0.clone()) else {
            return;
        };
        cloister.update(cx, |c, cx| {
            c.add_entry(None, EntryKind::Domain, &input, cx);
        });
        let notice = cloister.read(cx).blocklists_notice.clone();
        if notice
            .as_ref()
            .is_some_and(|n| n.kind == NoticeKind::Recorded)
        {
            self.site.update(cx, |s, cx| s.set_value("", window, cx));
        }
        self.notice = notice;
        cx.notify();
    }
}

impl Render for QuickAdd {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.palette();
        div()
            .size_full()
            .bg(p.ground)
            .text_color(p.ink)
            .font_family(SANS)
            .px(space::S6)
            .py(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(Type::Heading.apply(div()).child("Add a site to Blocklists"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(
                        div().flex_1().border_b_1().border_color(p.ink).child(
                            Input::new(&self.site)
                                .appearance(false)
                                .bordered(false)
                                .h(px(40.))
                                .px_0(),
                        ),
                    )
                    .child(quiet_button(
                        &p,
                        "quick-add",
                        "Add",
                        cx.listener(|this, _, window, cx| this.add(window, cx)),
                    )),
            )
            .children(self.notice.as_ref().map(|n| ui::notice_arriving(&p, n)))
            .child(
                Type::Label
                    .apply(div())
                    .font_weight(FontWeight::NORMAL)
                    .text_color(p.ink_3)
                    .child(format!(
                        "It goes to {} and applies now. Move it on the Blocking page.",
                        cloister_app_model::title(&cloister_core::default_blocklist())
                    )),
            )
    }
}
