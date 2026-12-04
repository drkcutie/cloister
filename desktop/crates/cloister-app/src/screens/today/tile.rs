//! What every tile on Today is built from: the tile itself, standing on the soft lift
//! (ADR 0009), and the ⓘ beside a term, which shows the term's plain meaning on hover.

use std::sync::Arc;
use std::time::Duration;

use cloister_app_model::{IconWeight, Info};
use gpui_kit::base::motion::{transition, Transition};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::icons::Phosphor;
use crate::theme::{self, motion, radius, space, Palette, Type, SANS};

/// How long the pointer rests on an ⓘ before its meaning shows (doc 59, R5 Q3).
const INFO_DELAY: Duration = Duration::from_millis(300);

/// The meaning's widest, at full size: about 40 characters a line, so a two-sentence meaning
/// is a few easy lines rather than one long one.
const TIP_WIDTH: f32 = 340.;
/// Its text at full size: Source Sans 3 16/26, the reading size, with room between lines.
const TIP_TEXT: f32 = 16.;
const TIP_LINE: f32 = 26.;
/// The space between its paragraphs.
const TIP_PARAGRAPH: f32 = 10.;
/// Its padding, across and down.
const TIP_PAD_X: f32 = 20.;
const TIP_PAD_Y: f32 = 16.;
/// The ⓘ itself.
const INFO_ICON: Pixels = px(22.);
/// The gap between the ⓘ and the cloud's corner.
const TIP_GAP: Pixels = px(6.);

/// A tile: the surface tone on the soft lift, card corners, an even 24 px inside (ADR 0009). Its
/// content never makes the page scroll: a list inside scrolls in the tile.
pub fn tile(p: &Palette) -> Div {
    div()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .p(space::S6)
        .bg(p.surface)
        .rounded(radius::CARD)
        .shadow(theme::lift())
        .overflow_hidden()
}

/// A tile's title: a small label, with the ⓘ after it when the term has one.
pub fn title(id: &'static str, text: &str, info: Option<Info>, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(space::S1)
        .child(
            Type::TileTitle
                .apply(div())
                .text_color(p.ink_2)
                .child(text.to_uppercase()),
        )
        .children(info.map(|info| self::info(id, info, p)))
}

/// The ⓘ: Phosphor's `info` in `ink_3`, darkening to ink on hover. After [`INFO_DELAY`] the
/// term's meaning swells out of the ⓘ's corner like a cloud ([`motion::TIP_GROW`]), and draws
/// back into it when the pointer leaves ([`motion::TIP_SHRINK`]). It grows down and to the
/// right, or down and to the left near the window's right edge.
pub fn info(id: &'static str, info: Info, p: &Palette) -> InfoTip {
    InfoTip { id, info, p: *p }
}

#[derive(IntoElement)]
pub struct InfoTip {
    id: &'static str,
    info: Info,
    p: Palette,
}

/// Whether the meaning shows, kept while the ⓘ is drawn.
#[derive(Default)]
struct Tip {
    hovered: bool,
    shown: bool,
    /// Grow toward the left: the ⓘ is too near the window's right edge.
    leftward: bool,
    _wait: Option<Task<()>>,
}

impl RenderOnce for InfoTip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let InfoTip { id, info, p } = self;
        let tip = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(id.into()), "tip".into()),
            cx,
            |_, _| Tip::default(),
        );
        let (shown, leftward) = {
            let t = tip.read(cx);
            (t.shown, t.leftward)
        };

        // One progress, 0 to 1, run linearly: the cloud eases each of its pieces itself, so
        // running it back draws the same cloud in reverse.
        let policy = if crate::cat::reduce_motion() {
            Transition::new(Duration::ZERO)
        } else if shown {
            Transition::new(motion::TIP_GROW).ease(|t| t)
        } else {
            Transition::new(motion::TIP_SHRINK).ease(|t| t)
        };
        let progress: f32 = transition(
            ElementId::NamedChild(Arc::new(id.into()), "tip-scale".into()),
            if shown { 1. } else { 0. },
            policy,
            window,
            cx,
        );

        let icon = Button::new(id)
            .text()
            .small()
            .text_color(p.ink_3)
            .icon(
                Icon::new(Phosphor(
                    cloister_app_model::Icon::Info,
                    IconWeight::Regular,
                ))
                .size(INFO_ICON),
            )
            .accessibility_label(info.text());

        div()
            .id(ElementId::NamedChild(Arc::new(id.into()), "trigger".into()))
            .relative()
            .flex_none()
            .on_hover({
                let tip = tip.clone();
                move |hovered, window, cx| {
                    let leftward =
                        window.mouse_position().x + px(TIP_WIDTH + 2. * ROOM_SIDE) + space::S2
                            > window.viewport_size().width;
                    let hovered = *hovered;
                    tip.update(cx, |t, cx| {
                        t.hovered = hovered;
                        if hovered {
                            t.leftward = leftward;
                            if !t.shown {
                                t._wait = Some(cx.spawn(async move |this, cx| {
                                    cx.background_executor().timer(INFO_DELAY).await;
                                    this.update(cx, |t, cx| {
                                        if t.hovered {
                                            t.shown = true;
                                            cx.notify();
                                        }
                                    })
                                    .ok();
                                }));
                            }
                        } else {
                            t.shown = false;
                            t._wait = None;
                        }
                        cx.notify();
                    });
                }
            })
            .child(icon)
            .when(progress > 0.001, |d| {
                d.child(
                    // A point just under the ⓘ's bottom corner: where the cloud grows from.
                    div()
                        .absolute()
                        .bottom(-TIP_GAP)
                        .size_0()
                        .map(|d| if leftward { d.right_0() } else { d.left_0() })
                        .child(
                            deferred(
                                anchored()
                                    .anchor(if leftward {
                                        Anchor::TopRight
                                    } else {
                                        Anchor::TopLeft
                                    })
                                    // The room kept for the lobes: pull the words' box back
                                    // under the ⓘ, so the first dome rises just under it, and let
                                    // the cloud drift up as it forms.
                                    .offset(point(
                                        px(if leftward {
                                            ROOM_SIDE + 12.
                                        } else {
                                            -ROOM_SIDE - 12.
                                        }),
                                        px(-8. + 6. * (1. - ease_out(progress))),
                                    ))
                                    .snap_to_window_with_margin(space::S2)
                                    .child(cloud(info.text(), progress, leftward, &p)),
                            )
                            .with_priority(1),
                        ),
                )
            })
    }
}

/// The cloud's domes on the box the words sit in, drawn flat in the manner of a vector
/// cloud: a bright rim, a pale tinted inside, bright arcs where billows overlap, and a flat
/// baseline with small mounds along it. Each is (x, y, radius): x a fraction of the box's
/// width from the side nearest the ⓘ, y a fraction of its height, the radius a fraction of
/// its width. Domes stand up along the top, biggest in the middle; the two at the sides rest
/// on the baseline.
const DOMES: [(f32, f32, f32); 6] = [
    // Along the top, from the ⓘ outward. Their centres sit a little inside the top edge.
    (0.14, 0.06, 0.13),
    (0.37, 0.10, 0.19),
    (0.64, 0.10, 0.22),
    (0.88, 0.08, 0.14),
    // The sides, resting on the baseline (their y is worked out from their radius).
    (0.00, f32::NAN, 0.15),
    (1.00, f32::NAN, 0.17),
];

/// Billows inside the cloud, low down, each shown only as a bright arc over the tint: (x,
/// radius), resting on the baseline so nothing shows below it.
/// Two sit in the side domes, beside the words; the middle one is small and the words
/// keep clear of it.
const BILLOWS: [(f32, f32); 3] = [(-0.03, 0.10), (0.50, 0.07), (1.03, 0.11)];
/// Room under the words for the middle billow.
const BILLOW_ROOM: f32 = 34.;

/// Mounds on the baseline, as (x, half width, height), fractions of the box's width. The
/// first and last trail off past the cloud's ends, as wisps.
const MOUNDS: [(f32, f32, f32); 6] = [
    (-0.20, 0.07, 0.025),
    (0.10, 0.06, 0.03),
    (0.36, 0.08, 0.035),
    (0.63, 0.07, 0.03),
    (0.90, 0.06, 0.028),
    (1.22, 0.08, 0.028),
];

/// Room kept around the words' box for the domes: above, at the sides, below.
const ROOM_TOP: f32 = 64.;
const ROOM_SIDE: f32 = 92.;
const ROOM_BOTTOM: f32 = 12.;
/// The box's top corners, under the domes, and its bottom ones, on the flat baseline.
const BOX_TOP_RADIUS: f32 = 40.;
const BOX_BOTTOM_RADIUS: f32 = 6.;
/// How far a dome's tint sits down and to the far side inside it, as a share of its radius:
/// what leaves its bright rim.
const RIM: f32 = 0.14;

/// The share of the progress over which the domes start swelling, nearest the ⓘ first, and
/// how long one takes.
const DOME_STAGGER: f32 = 0.25;
const DOME_GROW: f32 = 0.45;

/// The cloud's shapes at one moment of its forming.
struct CloudShape {
    body: Bounds<Pixels>,
    top_radius: f32,
    bottom_radius: f32,
    domes: Vec<(Point<Pixels>, f32)>,
    billows: Vec<(Point<Pixels>, f32)>,
    /// (centre on the baseline, half width, height).
    mounds: Vec<(Point<Pixels>, f32, f32)>,
    /// Which way the tint sits off each dome: away from the ⓘ, and down.
    rim: Point<f32>,
}

/// The term's meaning in a small flat cloud at `progress` (0 nothing, 1 formed).
///
/// Drawn in the manner of a flat vector cloud: the whole silhouette in a bright rim colour,
/// a pale tint inside it set down and away a little so each dome keeps a bright crescent, a
/// few bright arcs where billows overlap low down, and small bright mounds on a flat
/// baseline, trailing off at the ends. A faint ambient shade under it keeps it off the tile.
///
/// It forms out of the ⓘ: every dome sets out from the dome under the ⓘ and travels to its
/// place as it swells, nearest first, overshooting a little, while the box between them
/// spreads out behind; the words come through once it has formed. Run backwards, it draws
/// back into the ⓘ. The words never scale: they wrap once and stay put.
fn cloud(text: &'static str, progress: f32, leftward: bool, p: &Palette) -> Div {
    let t = progress.clamp(0., 1.);
    let p = *p;
    let words = smoothstep((t - 0.6) / 0.35);

    let shape = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let b = Bounds {
                origin: point(
                    bounds.origin.x + px(ROOM_SIDE),
                    bounds.origin.y + px(ROOM_TOP),
                ),
                size: size(
                    bounds.size.width - px(2. * ROOM_SIDE),
                    bounds.size.height - px(ROOM_TOP + ROOM_BOTTOM),
                ),
            };
            let shape = cloud_shape(b, t, leftward);

            let fade = (t * 4.).min(1.);
            let with = |c: Hsla, a: f32| Hsla { a: a * fade, ..c };
            let rim = Hsla {
                l: (p.surface.l + 0.04).min(1.),
                s: p.surface.s * 0.3,
                ..p.surface
            };
            let tint = Hsla {
                h: p.accent.h,
                s: (p.accent.s * 0.3).min(0.3),
                l: (p.surface.l - 0.045).max(0.),
                a: 1.,
            };

            let mut paint = |build: &dyn Fn(&mut PathBuilder), color: Hsla| {
                let mut path = PathBuilder::fill().with_style(PathStyle::Fill(
                    FillOptions::default().with_fill_rule(FillRule::NonZero),
                ));
                build(&mut path);
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };

            // A faint ambient shade under the silhouette, so it lifts off the tile.
            for (grow, drop, a) in [(8., 6., 0.02), (4., 4., 0.03), (1.5, 2., 0.04)] {
                paint(
                    &|path| silhouette(path, &shape, grow, point(px(0.), px(drop))),
                    with(p.ink, a),
                );
            }
            // The rim: the whole silhouette, bright.
            paint(
                &|path| silhouette(path, &shape, 0., point(px(0.), px(0.))),
                with(rim, 1.),
            );
            // The tint inside: each dome set down and away so its rim shows; the box inset
            // the same way, down to the baseline.
            paint(
                &|path| {
                    let body = shape.body;
                    let inset = 10. * (body.size.width.as_f32() / 400.).min(1.);
                    let tinted = Bounds::from_corners(
                        point(
                            body.origin.x + px(inset * (1. + shape.rim.x)),
                            body.origin.y + px(inset * 1.4),
                        ),
                        point(
                            body.origin.x + body.size.width - px(inset * (1. - shape.rim.x)),
                            body.origin.y + body.size.height,
                        ),
                    );
                    rect(
                        path,
                        tinted,
                        shape.top_radius * 0.8,
                        shape.bottom_radius,
                        point(px(0.), px(0.)),
                    );
                    for &(c, r) in &shape.domes {
                        let off = point(px(shape.rim.x * r * RIM), px(shape.rim.y * r * RIM));
                        circle(path, c + off, r * (1. - RIM));
                    }
                },
                with(tint, 1.),
            );
            // The billows low down: a bright dome, its tint set in, leaving a bright arc.
            for &(c, r) in &shape.billows {
                paint(&|path| circle(path, c, r), with(rim, 1.));
                let off = point(px(shape.rim.x * r * 0.16), px(shape.rim.y * r * 0.14));
                paint(&|path| circle(path, c + off, r * 0.84), with(tint, 1.));
            }
            // The bright mounds on the baseline.
            paint(
                &|path| {
                    for &(c, half, height) in &shape.mounds {
                        mound(path, c, half, height);
                    }
                },
                with(rim, 1.),
            );
        },
    )
    .absolute()
    .inset_0();

    div()
        .relative()
        .pt(px(ROOM_TOP))
        .px(px(ROOM_SIDE))
        .pb(px(ROOM_BOTTOM))
        .child(shape)
        .child(
            div()
                .relative()
                .max_w(px(TIP_WIDTH))
                .flex()
                .flex_col()
                .gap(px(TIP_PARAGRAPH))
                .px(px(TIP_PAD_X))
                .pt(px(TIP_PAD_Y))
                .pb(px(TIP_PAD_Y + BILLOW_ROOM))
                .top(px(3. * (1. - words)))
                .opacity(words)
                .font_family(SANS)
                .font_weight(FontWeight::NORMAL)
                .text_size(px(TIP_TEXT))
                .line_height(px(TIP_LINE))
                .text_color(p.ink)
                .children(text.split("\n\n").map(|para| div().child(para))),
        )
}

/// Where everything is at `t`, for the words' box `b`.
fn cloud_shape(b: Bounds<Pixels>, t: f32, leftward: bool) -> CloudShape {
    let (x0, y0) = (b.origin.x.as_f32(), b.origin.y.as_f32());
    let (w, h) = (b.size.width.as_f32(), b.size.height.as_f32());
    let side = |fx: f32| if leftward { 1. - fx } else { fx };

    // Where it grows from: the top of the dome under the ⓘ.
    let (fx, fy, fr) = DOMES[0];
    let origin = (x0 + side(fx) * w, y0 + fy * h - fr * w);
    let whole = 0.3 + 0.7 * ease_out_back((t / 0.6).clamp(0., 1.));
    // A point `reach` of the way from the origin to (x, y), at the cloud's size now.
    let place = |x: f32, y: f32, reach: f32| {
        point(
            px(origin.0 + (x - origin.0) * reach * whole),
            px(origin.1 + (y - origin.1) * reach * whole),
        )
    };
    let swell = |fx: f32, fy: f32| {
        let near = (fx * fx + fy.clamp(0., 1.).powi(2)).sqrt() / 2f32.sqrt();
        ((t - DOME_STAGGER * near) / DOME_GROW).clamp(0., 1.)
    };
    // The billows' arcs and the mounds come last, once the domes have filled the shape,
    // so none of them floats on its own.
    let settle = |fx: f32| ((t - 0.5 - 0.1 * fx.clamp(0., 1.)) / 0.35).clamp(0., 1.);

    let domes = DOMES
        .iter()
        .map(|&(fx, fy, fr)| {
            let r = fr * w;
            let resting = fy.is_nan();
            let y = if resting { y0 + h - r } else { y0 + fy * h };
            // The side domes go out with the box, not ahead of it, so none floats alone.
            let local = if resting {
                smoothstep((t - 0.3) / 0.45)
            } else {
                swell(fx, (y - y0) / h)
            };
            (
                place(x0 + side(fx) * w, y, ease_out(local)),
                r * ease_out_back(local).max(0.) * whole,
            )
        })
        .collect();
    let billows = BILLOWS
        .iter()
        .map(|&(fx, fr)| {
            let r = fr * w;
            let local = settle(fx);
            (
                place(x0 + side(fx) * w, y0 + h - r, ease_out(local)),
                r * ease_out_back(local).max(0.) * whole,
            )
        })
        .collect();
    let mounds = MOUNDS
        .iter()
        .map(|&(fx, half, height)| {
            let local = settle(fx);
            let grown = ease_out_back(local).max(0.) * whole;
            (
                place(x0 + side(fx) * w, y0 + h, ease_out(local)),
                half * w * grown,
                height * w * grown,
            )
        })
        .collect();

    // The box between the domes spreads out from the origin behind them, never ahead.
    let spread = ease_out(smoothstep((t - 0.25) / 0.5));
    let body = Bounds::from_corners(place(x0, y0, spread), place(x0 + w, y0 + h, spread));
    // While it spreads, the box is a soft blob; it squares its corners and flattens its
    // bottom only as it settles.
    let most = (body.size.height.as_f32() / 2.).min(body.size.width.as_f32() / 2.);
    let settled = smoothstep((t - 0.55) / 0.35);
    let top_radius = most + (BOX_TOP_RADIUS * whole - most) * settled;
    let bottom_radius = most + (BOX_BOTTOM_RADIUS - most) * settled;

    CloudShape {
        body,
        top_radius,
        bottom_radius,
        domes,
        billows,
        mounds,
        rim: point(if leftward { -1. } else { 1. }, 1.),
    }
}

/// The cloud's silhouette, `grow` px larger all round and moved by `by`: the box, the domes
/// and the mounds as one shape.
fn silhouette(path: &mut PathBuilder, s: &CloudShape, grow: f32, by: Point<Pixels>) {
    rect(path, s.body, s.top_radius + grow, s.bottom_radius, by);
    let base = s.body.origin.y + s.body.size.height;
    for &(c, r) in &s.domes {
        circle(path, c + by, r + grow);
    }
    for &(c, half, height) in &s.mounds {
        mound(path, point(c.x, base) + by, half + grow, height + grow);
    }
}

/// A rectangle with `top` corners above and `bottom` ones below, clockwise, moved by `by`.
fn rect(path: &mut PathBuilder, b: Bounds<Pixels>, top: f32, bottom: f32, by: Point<Pixels>) {
    let (l, t) = (b.origin.x.as_f32(), b.origin.y.as_f32());
    let (r, btm) = (l + b.size.width.as_f32(), t + b.size.height.as_f32());
    if r - l < 1. || btm - t < 1. {
        return;
    }
    let most = ((r - l) / 2.).min((btm - t) / 2.);
    let (kt, kb) = (top.min(most).max(0.), bottom.min(most).max(0.));
    let at = |x: f32, y: f32| point(px(x), px(y)) + by;
    path.move_to(at(l + kt, t));
    path.line_to(at(r - kt, t));
    path.arc_to(point(px(kt), px(kt)), px(0.), false, true, at(r, t + kt));
    path.line_to(at(r, btm - kb));
    path.arc_to(point(px(kb), px(kb)), px(0.), false, true, at(r - kb, btm));
    path.line_to(at(l + kb, btm));
    path.arc_to(point(px(kb), px(kb)), px(0.), false, true, at(l, btm - kb));
    path.line_to(at(l, t + kt));
    path.arc_to(point(px(kt), px(kt)), px(0.), false, true, at(l + kt, t));
    path.close();
}

/// A circle, clockwise, so that with the rest it fills as one shape.
fn circle(path: &mut PathBuilder, c: Point<Pixels>, r: f32) {
    if r <= 0.5 {
        return;
    }
    let radii = point(px(r), px(r));
    path.move_to(c + point(px(r), px(0.)));
    path.arc_to(radii, px(0.), false, true, c - point(px(r), px(0.)));
    path.arc_to(radii, px(0.), false, true, c + point(px(r), px(0.)));
    path.close();
}

/// A mound standing on the baseline at `c`: half an ellipse, `half` wide each way and
/// `height` tall, clockwise.
fn mound(path: &mut PathBuilder, c: Point<Pixels>, half: f32, height: f32) {
    if half <= 0.5 || height <= 0.5 {
        return;
    }
    path.move_to(c - point(px(half), px(0.)));
    path.arc_to(
        point(px(half), px(height)),
        px(0.),
        false,
        true,
        c + point(px(half), px(0.)),
    );
    path.close();
}

/// Ease-out-back: past 1 by a little near the end, then settling onto it.
fn ease_out_back(t: f32) -> f32 {
    let c1 = motion::TIP_OVERSHOOT;
    let c3 = c1 + 1.;
    let u = t - 1.;
    1. + c3 * u * u * u + c1 * u * u
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
