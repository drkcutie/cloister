//! Small building blocks shared by the screens. All styling comes from [`crate::theme`].

use std::sync::{Arc, LazyLock};

use cloister_app_model::{Notice, NoticeKind};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{depth, motion, radius, space, Palette, Type};

static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../assets/logo/logo-mark-256.png").to_vec(),
    ))
});

/// The logo (the dachshund in its teal cloak, cut out of its tile so it sits straight on the
/// panel; its cream sticker outline carries it on any ground) with the wordmark.
pub fn wordmark(p: &Palette, size: f32) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(img(LOGO.clone()).size(px(30.)).flex_none())
        .child(
            Type::Title
                .apply(div())
                .text_size(px(size))
                .line_height(px(28.))
                .text_color(p.ink)
                .child("Cloister"),
        )
}

/// Section label: small brass capitals.
pub fn eyebrow(p: &Palette, text: &str) -> Div {
    Type::Eyebrow
        .apply(div())
        .text_color(p.brass)
        .child(text.to_uppercase())
}

/// A card: surface tone, 1px line, numbered heading (steps are numbered in brass).
pub fn card(p: &Palette, step: &str, heading: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(space::S3)
        .p(space::S6)
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .rounded(radius::CARD)
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(space::S3)
                .child(
                    Type::Figure(13.)
                        .apply(div())
                        .text_color(p.brass)
                        .child(step.to_string()),
                )
                .child(
                    Type::Heading
                        .apply(div())
                        .text_color(p.ink)
                        .child(heading.to_string()),
                ),
        )
}

/// A notice: a soft block, sunk for what is so, brass tint for what was recorded. Never an
/// error style.
pub fn notice(p: &Palette, n: &Notice) -> Div {
    let bg = match n.kind {
        NoticeKind::WhatIsSo => p.sunk,
        NoticeKind::Recorded => p.brass_tint,
    };
    div()
        .flex()
        .items_center()
        .gap(space::S3)
        .px(space::S4)
        .py(space::S3)
        .bg(bg)
        .rounded(radius::CONTROL)
        .child(
            Type::Body
                .apply(div())
                .text_color(p.ink)
                .child(n.text.clone()),
        )
}

/// Status: a word beside a square. No dots, no badges.
pub fn status(p: &Palette, word: impl Into<SharedString>, on: bool) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .size(px(8.))
                .flex_none()
                .bg(if on { depth(4) } else { p.line }),
        )
        .child(
            Type::Label
                .apply(div())
                .text_size(px(14.))
                .text_color(p.ink)
                .child(word.into()),
        )
}

/// A tag (Deep, Quit-Social Block, ...): a label in a soft box (never a pill), tone and a line.
pub fn tag(p: &Palette, text: &str) -> Div {
    Type::Label
        .apply(div())
        .flex_none()
        .px(space::S2)
        .bg(p.brass_tint)
        .border_1()
        .border_color(p.brass)
        .rounded(radius::SMALL)
        .text_color(p.ink)
        .child(text.to_string())
}

/// A grouped list: one rounded container with a hairline between rows (build each row with
/// [`list_row`]). Inside a card it takes the inner radius; one standing on the page ground
/// is a container itself, so give it `.rounded(radius::CARD).bg(p.surface)`.
pub fn grouped_list(p: &Palette, rows: impl IntoIterator<Item = impl IntoElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(p.line)
        .rounded(radius::CONTROL)
        .overflow_hidden()
        .children(rows.into_iter().enumerate().map(|(i, row)| {
            div()
                .when(i > 0, |d| d.border_t_1().border_color(p.line))
                .child(row)
        }))
}

/// A row of a [`grouped_list`]: inset 16px, at least a click target tall, its content spread
/// across. A row that answers the pointer paints its own hover across the full width.
pub fn list_row() -> Div {
    div()
        .min_h(space::TARGET)
        .px(space::S4)
        .flex()
        .justify_between()
        .items_center()
        .gap(space::S4)
}

/// A square check box drawn with tone and a line (no circles, no pills). When it changes,
/// the fill fades and its inner square grows from 4 to 8 px ([`motion::CHECK`], ease-out);
/// the first time it's drawn it's simply there. `id` must be unique on the screen.
pub fn check_square(id: impl Into<ElementId>, p: &Palette, checked: bool) -> CheckSquare {
    CheckSquare {
        id: id.into(),
        p: *p,
        checked,
    }
}

#[derive(IntoElement)]
pub struct CheckSquare {
    id: ElementId,
    p: Palette,
    checked: bool,
}

impl RenderOnce for CheckSquare {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::base::motion::{transition, Transition};
        let CheckSquare { id, p, checked } = self;
        let on: f32 = transition(
            ElementId::NamedChild(Arc::new(id), "check".into()),
            if checked { 1. } else { 0. },
            Transition::new(motion::CHECK).ease(ease_out_quint()),
            window,
            cx,
        );
        div()
            .size(px(20.))
            .flex_none()
            .relative()
            .rounded(radius::SMALL)
            .border_1()
            .border_color(if checked { depth(4) } else { p.ink_3 })
            .when(on > 0., |d| {
                d.child(
                    div()
                        .absolute()
                        .inset(px(-1.))
                        .rounded(radius::SMALL)
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(depth(4))
                        .opacity(on)
                        .child(div().size(px(4. + 4. * on)).bg(p.on_deep)),
                )
            })
    }
}

/// A notice that has just been raised by something the person did (saved, refused,
/// recorded): it arrives like a screen does ([`fade_in`]), keyed on its text, so a new
/// notice arrives again. Notices that are part of a page from the start use [`notice`].
pub fn notice_arriving(p: &Palette, n: &Notice) -> AnyElement {
    fade_in(
        SharedString::from(format!("notice:{}", n.text)),
        notice(p, n),
    )
}

/// An absolutely placed piece (a Slot on a timeline) arriving at `top`: it fades in as it
/// rises [`motion::RISE`] px onto its place ([`motion::ARRIVE`], ease-out). Under the
/// system's reduce-motion setting it is simply there.
pub fn arrive_at<E>(id: impl Into<ElementId>, el: E, top: Pixels) -> AnyElement
where
    E: Styled + IntoElement + 'static,
{
    if crate::cat::reduce_motion() {
        return el.top(top).into_any_element();
    }
    el.with_animation(
        id,
        Animation::new(motion::ARRIVE).with_easing(ease_out_quint()),
        move |el, t| el.opacity(t).top(top + px(motion::RISE * (1. - t))),
    )
    .into_any_element()
}

/// A screen, tab or step arriving whenever `id` changes: it fades in as it rises
/// [`motion::RISE`] px ([`motion::ARRIVE`], ease-out). Under the system's reduce-motion
/// setting it is simply there.
pub fn fade_in(id: impl Into<ElementId>, el: Div) -> AnyElement {
    if crate::cat::reduce_motion() {
        return el.into_any_element();
    }
    el.relative()
        .with_animation(
            id,
            Animation::new(motion::ARRIVE).with_easing(ease_out_quint()),
            |el, t| el.opacity(t).top(px(motion::RISE * (1. - t))),
        )
        .into_any_element()
}

/// A gpui-kit [`Button`](gpui_kit::component::button::Button) that sinks [`motion::PRESS_DEPTH`] px
/// under the pointer and springs back when let go, on top of the variant's own press
/// colour (#55). GPUI can't scale a box, so the press is a key going down. Under the
/// system's reduce-motion setting only the colour changes.
pub fn press(button: gpui_kit::component::button::Button) -> Press {
    Press {
        button,
        enabled: true,
    }
}

#[derive(IntoElement)]
pub struct Press {
    button: gpui_kit::component::button::Button,
    enabled: bool,
}

impl Press {
    /// Anything more on the button itself (a hover listener, say).
    pub fn button(
        mut self,
        f: impl FnOnce(gpui_kit::component::button::Button) -> gpui_kit::component::button::Button,
    ) -> Self {
        self.button = f(self.button);
        self
    }

    /// A disabled button doesn't press.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl RenderOnce for Press {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::base::motion::{spring, Spring};
        let Press {
            mut button,
            enabled,
        } = self;
        let Some(id) = button.interactivity().element_id.clone() else {
            return button;
        };
        if !enabled {
            return button;
        }
        let key = ElementId::NamedChild(Arc::new(id.clone()), "press".into());
        let pressed = window.use_keyed_state(key, cx, |_, _| false);
        let down = *pressed.read(cx);
        let policy = if down {
            Spring::new(motion::PRESS_DOWN)
        } else {
            Spring::new(motion::PRESS_UP).with_damping(motion::PRESS_UP_DAMPING)
        };
        let depth = if down { motion::PRESS_DEPTH } else { 0. };
        let offset: f32 = spring((id, "press-offset"), depth, policy, window, cx);
        let set = |state: Entity<bool>, value: bool| {
            move |_: &MouseUpEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |down, cx| {
                    if *down != value {
                        *down = value;
                        cx.notify();
                    }
                })
            }
        };
        let press = pressed.clone();
        button
            .relative()
            .top(px(offset))
            .capture_any_mouse_down(move |e, _, cx| {
                if e.button == MouseButton::Left {
                    press.update(cx, |down, cx| {
                        *down = true;
                        cx.notify();
                    })
                }
            })
            .capture_any_mouse_up(set(pressed.clone(), false))
            .on_mouse_up_out(MouseButton::Left, set(pressed, false))
    }
}
