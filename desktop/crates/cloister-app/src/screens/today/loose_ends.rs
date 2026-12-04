//! The Loose Ends tile: "Loose Ends ⓘ" with a count, the open ones (scrolling inside the tile
//! when they don't fit), and "+ Capture a Loose End" right after the last one. Ticking one lets
//! it go: it leaves the list, and tonight's Shutdown Ritual no longer shows it. A refusal shows
//! in the notice strip above the tiles. One let go folds away where it was: ticked, it fades,
//! then its row closes up (#68).
//!
//! Capturing works the way a to-do list's "Add task" does: "+ Capture a Loose End" is a quiet
//! row until it's clicked, then it opens into a small editor: the field, then ✕ (Cancel) and ↵ (Capture).
//! Enter captures and keeps the editor open for the next one; Escape, Cancel, or leaving it
//! empty closes it again. Its state lives in the tile's own element state, so Today needs no
//! field for it.

use cloister_app_model::{IconWeight, LooseEndLine, LooseEndsTile, Notice};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, Icon, Sizable as _};
use gpui_kit::*;

use super::tile;
use crate::icons::Phosphor;
use crate::state::CloisterHandle;
use crate::theme::{radius, space, today, Palette, Type};

const PROMPT: &str = "Capture a Loose End";
const PLACEHOLDER: &str = "What's left hanging?";

/// `lines` are the open Loose Ends with any let go folding away, as `TodayMotion` says.
pub fn render(t: &LooseEndsTile, lines: Vec<LooseEndLine>, p: &Palette) -> Div {
    let heading = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .pb(space::S3)
        .child(tile::title("info-loose-ends", t.title, Some(t.info), p))
        .child(
            Type::BodySmall
                .apply(div())
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.ink_3)
                .child(t.count.clone()),
        );

    let rows = lines.into_iter().map(|line| {
        let item = line.row;
        let check = Checkbox::new(SharedString::from(format!("let-go-{}", item.id)))
            .label(item.text.clone())
            .text_size(px(16.))
            .text_color(p.ink);
        match line.fold {
            None => {
                let id = item.id.clone();
                div().py(space::S2).child(
                    check
                        .cursor_pointer()
                        .checked(false)
                        .on_click(move |_, _, cx| let_go(&id, cx)),
                )
            }
            Some(fold) => div()
                .flex_none()
                .overflow_hidden()
                .opacity(fold.opacity)
                .max_h(px(today::LOOSE_END_ROW * fold.height))
                .py(space::S2 * fold.height)
                .child(check.checked(true)),
        }
    });

    tile::tile(p).child(heading).child(
        div()
            .id("loose-ends")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(rows)
            .child(
                div()
                    .flex_none()
                    .pt(space::S1)
                    .child(CaptureField { p: *p }),
            ),
    )
}

/// "+ Capture a Loose End", and the editor it opens into.
#[derive(IntoElement)]
struct CaptureField {
    p: Palette,
}

/// The field, whether the editor is open, and the field's events, kept while Today is drawn.
struct Capture {
    input: Entity<InputState>,
    open: bool,
    _events: Subscription,
}

impl Capture {
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.input.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        self.input.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }
}

impl RenderOnce for CaptureField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let capture = window.use_keyed_state("loose-ends-capture", cx, |window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(PLACEHOLDER));
            let events = cx.subscribe_in(
                &input,
                window,
                |this: &mut Capture, input, event, window, cx| {
                    match event {
                        InputEvent::PressEnter { .. } => {
                            record(input, window, cx);
                            cx.notify();
                        }
                        // Leaving it empty closes it, as clicking away from an empty task does.
                        InputEvent::Blur if input.read(cx).value().trim().is_empty() => {
                            this.close(window, cx)
                        }
                        // Capture is enabled only with something in the field.
                        InputEvent::Change => cx.notify(),
                        _ => {}
                    }
                },
            );
            Capture {
                input,
                open: false,
                _events: events,
            }
        });

        let (open, input) = {
            let c = capture.read(cx);
            (c.open, c.input.clone())
        };

        if !open {
            let row = Button::new("capture-loose-end")
                .text()
                .cursor_pointer()
                .h(px(today::LOOSE_END_ROW))
                .gap(space::S2)
                .text_size(px(16.))
                .text_color(p.ink_3)
                .icon(
                    Icon::new(Phosphor(
                        cloister_app_model::Icon::Plus,
                        IconWeight::Regular,
                    ))
                    .size_4()
                    .text_color(p.accent),
                )
                .label(PROMPT)
                .on_click(move |_, window, cx| capture.update(cx, |c, cx| c.open(window, cx)));
            // Sits at the start of the row, as a to-do list's "Add task" does.
            return div().flex().child(row).into_any_element();
        }

        let empty = input.read(cx).value().trim().is_empty();
        let focused = input.read(cx).focus_handle(cx).is_focused(window);
        div()
            .mt(space::S1)
            .flex()
            .flex_col()
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(if focused { p.ink_3 } else { p.line })
            .bg(p.surface)
            .capture_key_down({
                let capture = capture.clone();
                move |e: &KeyDownEvent, window, cx| {
                    if e.keystroke.key == "escape" {
                        capture.update(cx, |c, cx| c.close(window, cx));
                        cx.stop_propagation();
                    }
                }
            })
            .child(
                div().px(space::S1).py(space::S1).child(
                    Input::new(&input)
                        .appearance(false)
                        .text_size(px(16.))
                        .text_color(p.ink),
                ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(space::S2)
                    .px(space::S2)
                    .py(space::S2)
                    .border_t_1()
                    .border_color(p.line)
                    .child(
                        Button::new("capture-cancel")
                            .ghost()
                            .small()
                            .cursor_pointer()
                            .text_color(p.ink_3)
                            .icon(
                                Icon::new(Phosphor(
                                    cloister_app_model::Icon::X,
                                    IconWeight::Regular,
                                ))
                                .size_4(),
                            )
                            .accessibility_label("Cancel (Esc)")
                            .tooltip("Cancel (Esc)")
                            .on_click({
                                let capture = capture.clone();
                                move |_, window, cx| capture.update(cx, |c, cx| c.close(window, cx))
                            }),
                    )
                    .child(
                        Button::new("capture-add")
                            .primary()
                            .small()
                            .cursor_pointer()
                            .icon(
                                Icon::new(Phosphor(
                                    cloister_app_model::Icon::ArrowElbowDownLeft,
                                    IconWeight::Regular,
                                ))
                                .size_4(),
                            )
                            .accessibility_label("Capture (Enter)")
                            .tooltip("Capture (Enter)")
                            .disabled(empty)
                            .on_click(move |_, window, cx| {
                                record(&input, window, cx);
                                input.update(cx, |s, cx| s.focus(window, cx));
                            }),
                    ),
            )
            .into_any_element()
    }
}

/// Capture what the field holds; it empties once recorded.
fn record(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    let text = input.read(cx).value().to_string();
    if text.trim().is_empty() {
        return;
    }
    let recorded = with_account(cx, |device| LooseEndsTile::capture(device, &text));
    if recorded {
        input.update(cx, |s, cx| s.set_value("", window, cx));
    }
}

fn let_go(id: &str, cx: &mut App) {
    with_account(cx, |device| LooseEndsTile::let_go(device, id));
}

/// Send to the signed-in account and show what is so when it isn't recorded. Whether it was.
fn with_account(cx: &mut App, send: impl FnOnce(&cloister_sync::Device) -> Option<Notice>) -> bool {
    let Some(handle) = cx.try_global::<CloisterHandle>() else {
        return false;
    };
    let cloister = handle.0.clone();
    cloister.update(cx, |c, cx| {
        let notice = match c.signed_in_device() {
            Some(device) => send(device),
            None => Some(Notice::what_is_so(
                "Loose Ends are kept in your account. Sign in to capture them.",
            )),
        };
        let recorded = notice.is_none();
        c.notice = notice;
        cx.notify();
        recorded
    })
}
