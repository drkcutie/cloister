//! The Loose Ends tile: "Loose Ends ⓘ" with a count, the open ones (scrolling inside the tile
//! when they don't fit), and "+ Capture a Loose End" at its foot. Ticking one lets it go: it
//! leaves the list, and tonight's Shutdown Ritual no longer shows it. A refusal shows in the
//! notice strip above the tiles. One let go folds away where it was: ticked, it fades, then its
//! row closes up (#68).
//!
//! The capture field lives in the tile's own element state, so Today needs no field for it.

use cloister_app_model::{LooseEndLine, LooseEndsTile, Notice};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;

use super::tile;
use crate::state::CloisterHandle;
use crate::theme::{space, Palette, Type};

const PROMPT: &str = "+ Capture a Loose End";

/// About a row's height, for one folding away to close up from. GPUI can't measure a row to
/// animate its height, so a fold eases its max height down from this; it has faded by then.
const ROW: f32 = 40.;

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
            Type::Label
                .apply(div())
                .text_color(p.ink_3)
                .child(t.count.clone()),
        );

    let rows = lines.into_iter().map(|line| {
        let item = line.row;
        let check = Checkbox::new(SharedString::from(format!("let-go-{}", item.id)))
            .label(item.text.clone());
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
                .max_h(px(ROW * fold.height))
                .py(space::S2 * fold.height)
                .child(check.checked(true)),
        }
    });

    tile::tile(p)
        .child(heading)
        .child(
            div()
                .id("loose-ends")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(rows),
        )
        .child(div().flex_none().pt(space::S3).child(CaptureField))
}

/// "+ Capture a Loose End": a field that captures on Enter.
#[derive(IntoElement)]
struct CaptureField;

/// The field and its Enter subscription, kept while Today is drawn.
struct Capture {
    input: Entity<InputState>,
    _enter: Subscription,
}

impl RenderOnce for CaptureField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let capture = window.use_keyed_state("loose-ends-capture", cx, |window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(PROMPT));
            let enter = window.subscribe(&input, cx, |input, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    capture(&input, window, cx);
                }
            });
            Capture {
                input,
                _enter: enter,
            }
        });
        Input::new(&capture.read(cx).input)
    }
}

/// Capture what the field holds; it empties once recorded.
fn capture(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    let text = input.read(cx).value().to_string();
    let recorded = with_account(cx, |tile, device| tile.capture(device, &text));
    if recorded {
        input.update(cx, |s, cx| s.set_value("", window, cx));
    }
}

fn let_go(id: &str, cx: &mut App) {
    with_account(cx, |tile, device| tile.let_go(device, id));
}

/// Send to the signed-in account and show what is so when it isn't recorded. Whether it was.
fn with_account(
    cx: &mut App,
    send: impl FnOnce(&LooseEndsTile, &cloister_sync::Device) -> Option<Notice>,
) -> bool {
    let Some(handle) = cx.try_global::<CloisterHandle>() else {
        return false;
    };
    let cloister = handle.0.clone();
    cloister.update(cx, |c, cx| {
        let notice = match c.signed_in_device() {
            Some(device) => send(
                &c.today_page(Default::default(), Default::default())
                    .loose_ends,
                device,
            ),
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
